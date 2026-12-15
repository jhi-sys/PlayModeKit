use super::*;

// Match the bridge's allowlist. Each slice also stops after 3 ms in the Editor.
// Everything else, including asset reads and unknown tools, is a sequencing barrier.
fn eligible(item: &Value) -> bool {
    matches!(
        item["tool"].as_str(),
        Some("inspect_read" | "play_mode_status")
    ) && item["args"].get("asset_path").is_none()
}

const MAX_CALLS: usize = 500;

fn validate(calls: &[Value]) -> Res<()> {
    if !(1..=MAX_CALLS).contains(&calls.len()) {
        return Err(usage("Expected 1..500 calls"));
    }
    for item in calls {
        bridge::name(item["tool"].as_str().unwrap_or(""))?;
        if item.get("args").is_some_and(|a| !a.is_object())
            || item
                .as_object()
                .unwrap()
                .keys()
                .any(|k| k != "tool" && k != "args")
        {
            return Err(usage("Only tool and args are accepted"));
        }
    }
    Ok(())
}

// The completed prefix is also the cursor. Never restart the plan on an older
// bridge or retry a write after a transport failure.
fn execute(calls: &[Value], mut send: impl FnMut(&[Value]) -> Res<Value>) -> Res<Vec<Value>> {
    validate(calls)?;
    let mut done = Vec::with_capacity(calls.len());
    let mut group = true;
    while done.len() < calls.len() {
        let next = &calls[done.len()..];
        let count = if group {
            next.iter()
                .take(32)
                .take_while(|r| eligible(r))
                .count()
                .max(1)
        } else {
            1
        };
        let error = match send(&next[..count]) {
            Ok(v) if count == 1 => {
                done.push(v);
                continue;
            }
            Err(e) if count > 1 && e["code"] == "handler_not_found" => {
                group = false;
                continue;
            }
            Err(e) => e,
            Ok(mut reply) => {
                let failure = reply
                    .get_mut("failure")
                    .map(Value::take)
                    .unwrap_or(Value::Null);
                let rows = reply.get_mut("rows").and_then(Value::as_array_mut);
                // An empty success would stall the loop. A reported failure
                // needs a remaining slot in this exact slice.
                match rows {
                    Some(rows) if rows.len() <= count && !rows.is_empty() && failure.is_null() => {
                        done.append(rows);
                        continue;
                    }
                    Some(rows) if rows.len() < count && !failure.is_null() => {
                        done.append(rows);
                        failure
                    }
                    _ => err("protocol", "Invalid read batch response"),
                }
            }
        };
        return Err(
            json!({"code":"batch_failed","failedIndex":done.len(),"error":error,"completed":done}),
        );
    }
    Ok(done)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Column {
    tool: String,
    paths: Vec<String>,
    component_type: String,
    property_path: String,
}

impl Column {
    fn validate(&self) -> Res<()> {
        if self.tool != "inspect_read"
            || !(1..=MAX_CALLS).contains(&self.paths.len())
            || [&self.component_type, &self.property_path]
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 1024)
            || self.paths.iter().any(|p| p.trim().is_empty())
        {
            return Err(usage(
                "Expected inspect_read, 1..500 nonempty paths, component_type and property_path (up to 1024 bytes each)",
            ));
        }
        Ok(())
    }

    // Only a missing handler on the first request enables the old bridge fallback.
    // A short reply means the Editor reached its frame budget. Continue at its cursor.
    fn fetch(&self, mut send: impl FnMut(&Value) -> Res<Value>) -> Res<Option<Value>> {
        self.validate()?;
        let mut meta = Value::Null;
        let mut values = Vec::with_capacity(self.paths.len());
        while values.len() < self.paths.len() {
            let start = values.len();
            let end = (start + 32).min(self.paths.len());
            let body = json!({"paths": &self.paths[start..end],
                "component_type": self.component_type, "property_path": self.property_path});
            let failure = match send(&body) {
                Err(e) if start == 0 && e["code"] == "handler_not_found" => return Ok(None),
                Err(e) => e,
                Ok(mut reply) => {
                    let failure = reply
                        .get_mut("failure")
                        .map(Value::take)
                        .unwrap_or(Value::Null);
                    let Some(Value::Array(mut slice)) = reply.get_mut("values").map(Value::take)
                    else {
                        return Err(err("protocol", "Missing shared-property values"));
                    };
                    if slice.len() > end - start
                        || (slice.is_empty() && failure.is_null())
                        || (slice.len() == end - start && !failure.is_null())
                    {
                        return Err(err("protocol", "Invalid shared-property cursor"));
                    }
                    if !slice.is_empty() {
                        let fields = ["component", "property", "type"];
                        if !fields.iter().all(|k| reply[*k].is_string()) {
                            return Err(err("protocol", "Invalid shared-property metadata"));
                        }
                        if meta.is_null() {
                            meta = json!({"component":reply["component"],"property":reply["property"],"type":reply["type"]});
                        } else if fields.iter().any(|k| reply[*k] != meta[*k]) {
                            return Err(self.incompatible(start));
                        }
                        values.append(&mut slice);
                    }
                    if failure.is_null() {
                        continue;
                    }
                    failure
                }
            };
            let index = values.len();
            if failure["code"] == "incompatible_rows" {
                return Err(self.incompatible(index));
            }
            let completed: Vec<_> = values.into_iter().map(|value| json!({
                "component":meta["component"], "property":{"path":meta["property"],"type":meta["type"],"value":value}
            })).collect();
            return Err(
                json!({"code":"batch_failed","failedIndex":index,"failedPath":self.paths[index],
                "error":failure,"completed":completed}),
            );
        }
        meta["rows"] = Value::Array(
            self.paths
                .iter()
                .zip(values)
                .map(|(path, value)| Value::Array(vec![json!(path), value]))
                .collect(),
        );
        Ok(Some(meta))
    }

    fn incompatible(&self, i: usize) -> Value {
        json!({"code":"incompatible_rows","failedIndex":i,"failedPath":self.paths[i],
            "message":"Expected one shared property schema. Use an array of calls for heterogeneous results."})
    }

    fn calls(&self) -> Res<Vec<Value>> {
        self.validate()?;
        Ok(self.paths.iter().map(|path|json!({"tool":"inspect_read","args":{"object_path":path,"component_type":self.component_type,"property_path":self.property_path}})).collect())
    }

    fn compact(&self, mut rows: Vec<Value>) -> Res<Value> {
        // An alias can resolve to different property metadata on different
        // components. Never label one row with another row's type or path.
        let first = &rows[0];
        let mut result = json!({"component":first["component"],"property":first["property"]["path"],"type":first["property"]["type"]});
        for (i, row) in rows.iter().enumerate() {
            let p = &row["property"];
            if !row["component"].is_string()
                || !p["path"].is_string()
                || !p["type"].is_string()
                || p.get("value").is_none()
                || result["component"] != row["component"]
                || result["property"] != p["path"]
                || result["type"] != p["type"]
            {
                return Err(self.incompatible(i));
            }
        }
        result["rows"] = Value::Array(
            rows.iter_mut()
                .zip(&self.paths)
                .map(|(row, path)| Value::Array(vec![json!(path), row["property"]["value"].take()]))
                .collect(),
        );
        Ok(result)
    }
}

pub fn run(c: &mut Client, plan: Value) -> Res<Value> {
    let send = |c: &mut Client, slice: &[Value]| {
        if slice.len() > 1 {
            return c.read_batch(slice);
        }
        let item = &slice[0];
        c.call(
            item["tool"].as_str().unwrap(),
            item.get("args").cloned().unwrap_or_else(|| json!({})),
        )
    };
    if let Value::Array(calls) = plan {
        return execute(&calls, |s| send(c, s)).map(Value::Array);
    }
    let column: Column = serde_json::from_value(plan).map_err(|e| {
        usage(&format!(
            "Expected an array of calls or a shared inspect_read object: {e}"
        ))
    })?;
    if let Some(v) = column.fetch(|body| c.read_column(body))? {
        return Ok(v);
    }
    let calls = column.calls()?;
    let rows = execute(&calls, |s| send(c, s)).map_err(|mut e| {
        if let Some(path) = e["failedIndex"]
            .as_u64()
            .and_then(|n| column.paths.get(n as usize))
        {
            e["failedPath"] = json!(path);
        }
        e
    })?;
    column.compact(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read() -> Value {
        json!({"tool":"inspect_read","args":{"object_path":"/A"}})
    }
    #[test]
    fn group_only_adjacent_safe_reads() {
        let mut calls = vec![read(); 35];
        calls.extend([
            json!({"tool":"custom"}),
            json!({"tool":"inspect_read","args":{"asset_path":"Assets/A.prefab"}}),
            json!({"tool":"gameobject_create"}),
            read(),
            json!({"tool":"play_mode_status"}),
        ]);
        let mut sizes = Vec::new();
        let out = execute(&calls, |s| {
            sizes.push(s.len());
            if s.len() == 1 {
                return Ok(s[0].clone());
            }
            Ok(json!({"rows":&s[..s.len().min(30)]}))
        })
        .unwrap();
        assert_eq!(sizes, [32, 5, 1, 1, 1, 2]);
        assert_eq!(out, calls);
    }

    #[test]
    fn unsupported_bridge_never_repeats_a_write() {
        let calls = [json!({"tool":"edit"}), read(), read()];
        let mut sizes = vec![];
        let out = execute(&calls, |s| {
            sizes.push(s.len());
            if s.len() > 1 {
                Err(err("handler_not_found", "old bridge"))
            } else {
                Ok(s[0].clone())
            }
        })
        .unwrap();
        assert_eq!(sizes, [1, 2, 1, 1]);
        assert_eq!(out, calls);
    }

    #[test]
    fn preserves_global_failure_index_and_stops() {
        let calls = [
            read(),
            read(),
            json!({"tool":"edit"}),
            read(),
            read(),
            json!({"tool":"forbidden"}),
        ];
        let mut i = 0;
        let fail = execute(&calls, |_| {
            i += 1;
            Ok(match i {
                1 => json!({"rows":[1,2]}),
                2 => json!(3),
                3 => json!({"rows":[4],"failure":{"code":"invalid_params"}}),
                _ => unreachable!(),
            })
        })
        .unwrap_err();
        assert_eq!(fail["failedIndex"], 4);
        assert_eq!(fail["completed"], json!([1, 2, 3, 4]));
        assert_eq!(fail["error"]["code"], "invalid_params");
        assert!(execute(&[read(), read()], |_| Ok(json!({"rows":[]}))).is_err());
        assert!(
            execute(
                &[json!({"tool":"edit"}), json!({"tool":"xyz","extra":0})],
                |_| panic!()
            )
            .is_err()
        );
    }

    #[test]
    fn compact_slices_respect_cursor_and_metadata() {
        let col = Column {
            tool: "inspect_read".into(),
            component_type: "T".into(),
            property_path: "w".into(),
            paths: (0..40).map(|i| format!("/{i}")).collect(),
        };
        let mut offsets = Vec::new();
        let result = col
            .fetch(|body| {
                assert_eq!(body["component_type"], "T");
                let paths = body["paths"].as_array().unwrap();
                offsets.push((paths[0].clone(), paths.len()));
                Ok(
                    json!({"component":"T","property":"w","type":"String","values":
                paths.iter().take(18).collect::<Vec<_>>()}),
                )
            })
            .unwrap()
            .unwrap();
        assert_eq!(
            offsets,
            [(json!("/0"), 32), (json!("/18"), 22), (json!("/36"), 4)]
        );
        assert_eq!(result["rows"][39], json!(["/39", "/39"]));
        assert!(col.fetch(|_| Ok(json!({"values":[]}))).is_err());
        let mut n = 0;
        let bad = col
            .fetch(|_| {
                n += 1;
                Ok(json!({"component":"T","property":"w","type":n.to_string(),"values":[1]}))
            })
            .unwrap_err();
        assert_eq!(bad["code"], "incompatible_rows");
        assert_eq!(bad["failedPath"], "/1");
    }

    #[test]
    fn old_handler_falls_back_only_before_first_value() {
        let col: Column = serde_json::from_value(json!({"tool":"inspect_read",
            "component_type":"T","property_path":"w","paths":["/A","/B"]}))
        .unwrap();
        let missing = || err("handler_not_found", "old");
        assert!(col.fetch(|_| Err(missing())).unwrap().is_none());
        let bad=col.fetch(|v| if v["paths"][0]=="/A" {
            Ok(json!({"component":"T","property":"w","type":"ObjectReference","values":[null]}))
        } else {Err(missing())}).unwrap_err();
        assert_eq!(bad["failedIndex"], 1);
        assert_eq!(bad["failedPath"], "/B");
        assert_eq!(
            bad["completed"],
            json!([{"component":"T",
            "property":{"type":"ObjectReference","path":"w","value":null}}])
        );
    }

    #[test]
    fn column_is_explicit_and_lossless() {
        let mut plan = json!({"tool":"inspect_read","component_type":"C","property_path":"x","paths":["/한","/한"]});
        let mut col: Column = serde_json::from_value(plan.clone()).unwrap();
        assert_eq!(col.calls().unwrap().len(), 2);
        let mut row = json!({"component":"C","property":{"path":"x","type":"Integer","value":9007199254740993_u64}});
        let mut b = row.clone();
        b["property"]["value"] = Value::Null;
        assert_eq!(
            col.compact(vec![row.clone(), b.clone()]).unwrap()["rows"],
            json!([["/한", 9007199254740993_u64], ["/한", null]])
        );
        row["property"]["type"] = json!("Float");
        assert_eq!(col.compact(vec![row, b]).unwrap_err()["failedIndex"], 1);
        plan["extra"] = json!(true);
        assert!(serde_json::from_value::<Column>(plan).is_err());
        col.paths = vec!["/a".into(); 501];
        assert!(col.calls().is_err());
        col.paths = vec![" ".into()];
        assert!(col.calls().is_err());
    }
}
