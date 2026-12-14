using System;
using System.Collections.Generic;
using System.Linq;
using Newtonsoft.Json.Linq;
using UnityEditor;
using UnityEngine;
using UnityPilot.Editor.Handlers;
using UnityEngine.SceneManagement;
using UnityPilot.Editor.Core;
using UnityPilot.Editor.Core.Attributes;

namespace UnityPilot.Editor.Tools
{
    internal static class PilotApply
    {
        static readonly HashSet<string> Allowed = new HashSet<string> {
            "gameobject_create", "gameobject_duplicate", "gameobject_reparent",
            "gameobject_set_transform", "gameobject_set_active", "gameobject_add_component", "inspect_write"
        };
        static McpToolException Bad(string message) => new McpToolException("invalid_params",message);
        static void Only(JObject obj, params string[] names)
        {
            foreach (var prop in obj.Properties()) if (!names.Contains(prop.Name)) throw Bad("Unexpected key: " + prop.Name);
        }

        // Don't create throwaway components: Awake, OnValidate and custom
        // constructors can have irreversible side effects even in Edit Mode.
        sealed class Preview
        {
            readonly HashSet<string> planned = new HashSet<string>();
            readonly HashSet<GameObject> modified = new HashSet<GameObject>();
            public readonly JArray Deferred = new JArray();
            public int DeferredCount { get; private set; }
            void Defer(string reason)
            {
                DeferredCount++;
                if (Deferred.Count < 8) Deferred.Add(reason);
            }

            GameObject Resolve(string path, long? id)
            {
                if (!id.HasValue && path != null && planned.Contains("/" + path.Trim('/')))
                {
                    Defer("Planned target " + path);
                    return null;
                }
                var go = ObjectResolve.Object(path, id);
                if (EditorUtility.IsPersistent(go)) throw Bad("Only scene objects are allowed");
                return go;
            }

            public void Check(string name, JObject a, JObject components)
            {
                var parent = (string)a["parent_path"];
                var parentId = (long?)a["parent_instance_id"];
                GameObject parentGo = null;
                if (!string.IsNullOrEmpty(parent) || parentId.HasValue)
                    parentGo = Resolve(parent, parentId);
                if (name == "gameobject_create")
                {
                    var primitive = (string)a["primitive"];
                    string label = "GameObject";
                    if (!string.IsNullOrWhiteSpace(primitive))
                    {
                        if (!Enum.TryParse<PrimitiveType>(primitive, true, out var type) || !Enum.IsDefined(typeof(PrimitiveType),type))
                            throw Bad("Unknown primitive " + primitive);
                        label = type.ToString();
                    }
                    if (!string.IsNullOrWhiteSpace((string)a["name"])) label = (string)a["name"];
                    string prefix = parentGo != null ? ObjectResolve.PathOf(parentGo) : parent;
                    planned.Add("/" + ((prefix ?? "").Trim('/') + "/" + label).Trim('/'));
                    if (components != null)
                    {
                        foreach (var property in components.Properties())
                            GameObjectTools.FindComponentType(property.Name);
                        if (components.Count > 0) Defer("Component initialization on " + label);
                    }
                    return;
                }
                var path = (string)a["object_path"];
                var id = (long?)a["instance_id"];
                if (name == "inspect_write")
                {
                    var values = a["values"] as JObject;
                    if (values == null)
                    {
                        if (string.IsNullOrWhiteSpace((string)a["property_path"]) || a["value"] == null)
                            throw Bad("Supply property_path and value or values");
                        values = new JObject {[(string)a["property_path"]] = a["value"]};
                    }
                    if (values.Count == 0) throw Bad("Empty values");
                    void Inspect(GameObject target)
                    {
                        if (target == null) return;
                        if (modified.Contains(target))
                        {
                            Defer("Component layout changed on " + target.name);
                            return;
                        }
                        var obj = InspectorAccess.ResolveTarget(target, (string)a["component_type"],
                            (int?)a["component_index"] ?? 0, values.Properties().Select(p=>p.Name).ToArray());
                        using var buffer = new SerializedObject(obj);
                        var result = InspectorAccess.WriteProperties(buffer, values, obj.GetType().FullName, preview:true);
                        if (result["error"] != null) throw Bad((string)result["error"]);
                    }
                    if (a["object_paths"] is JArray paths)
                    {
                        if (paths.Count < 1 || paths.Count > 500 || path != null || id.HasValue)
                            throw Bad("Supply 1..500 object_paths without object_path or instance_id");
                        foreach (var item in paths) Inspect(Resolve((string)item, null));
                    }
                    else Inspect(Resolve(path,id));
                    return;
                }
                var go = Resolve(path,id);
                if (name == "gameobject_add_component")
                {
                    GameObjectTools.FindComponentType((string)a["component_type"]);
                    if (go != null) modified.Add(go);
                    Defer("Component initialization on " + (path ?? id.ToString()));
                }
                if (name == "gameobject_reparent" && parentGo != null && go != null && parentGo.transform.IsChildOf(go.transform))
                    throw Bad("Cannot parent an object to itself or its child");
                if (name == "gameobject_duplicate" && go != null && a["name"] != null)
                {
                    string source = ObjectResolve.PathOf(go);
                    planned.Add(source.Substring(0, source.LastIndexOf('/')+1) + (string)a["name"]);
                }
            }
        }

        // Use the outer apply group only. Keep the regular binder for dynamic
        // primitives, argument coercions, parenting and arbitrary transforms.
        static bool CanCreateRepeated(McpToolDescriptor tool, JObject args, int repeat)
        {
            if (repeat < 2 || tool.Name != "gameobject_create" ||
                tool.Method?.DeclaringType != typeof(GameObjectTools)) return false;
            foreach (var p in args.Properties())
            {
                switch (p.Name)
                {
                    case "primitive":
                        if (p.Value.Type != JTokenType.String || ((string)p.Value).Contains("{i}")) return false;
                        break;
                    case "name":
                        if (p.Value.Type != JTokenType.String) return false;
                        break;
                    case "collider":
                        if (p.Value.Type != JTokenType.Boolean) return false;
                        break;
                    default: return false;
                }
            }
            return true;
        }

        static void CreateRepeated(JObject args, JObject components, int repeat, int columns,
            double spacing, JArray paths, ref int done)
        {
            var primitive = GameObjectTools.ParsePrimitive((string)args["primitive"]);
            string template = (string)args["name"];
            bool indexed = template != null && template.Contains("{i}");
            bool collider = (bool?)args["collider"] ?? true;
            bool addComponents = components != null && components.Count > 0;

            for (int i = 0; i < repeat; i++)
            {
                string name = indexed ? template.Replace("{i}", i.ToString()) : template;
                var go = GameObjectTools.CreateObject(name, primitive, collider);
                if (columns > 0)
                    go.transform.localPosition = new Vector3((float)((i % columns) * spacing), 0,
                        (float)((i / columns) * spacing));

                // Component callbacks may inspect the current selection.
                if (addComponents || i == repeat - 1) Selection.activeGameObject = go;
                done++;
                if (paths.Count < 5) paths.Add(ObjectResolve.PathOf(go));
                if (!addComponents) continue;
                foreach (var component in components.Properties())
                {
                    var values = (JObject)component.Value;
                    GameObjectTools.AddComponentInGroup(go, GameObjectTools.FindComponentType(component.Name),
                        values.Count > 0 ? values : null);
                    done++;
                }
            }
        }

        // Guards are checked together on the main thread before any Undo or mutation.
        private static void CheckExpected(JToken expected)
        {
            if (expected == null) return;
            if (!(expected is JArray rows) || rows.Count < 1 || rows.Count > 128)
                throw Bad("expect requires 1..128 serialized property checks");
            foreach (var item in rows)
            {
                if (!(item is JObject row)) throw Bad("Expected an object in expect");
                Only(row, "object_path", "component_type", "component_index", "property_path", "value");
                string path = (string)row["object_path"], property = (string)row["property_path"];
                if (string.IsNullOrWhiteSpace(path) || !path.StartsWith("/") || string.IsNullOrWhiteSpace(property)
                    || !(row["value"] is JValue) || (row["component_index"] != null && row["component_index"].Type != JTokenType.Integer))
                    throw Bad("expect needs absolute object_path, property_path and a scalar value");
                var go = ObjectResolve.Object(path, null);
                if (EditorUtility.IsPersistent(go)) throw Bad("Only scene objects are allowed");
                var target = InspectorAccess.ResolveTarget(go, (string)row["component_type"],
                    (int?)row["component_index"] ?? 0, new[] { property });
                using var serialized = new SerializedObject(target);
                var prop = SerializedPropertyPath.Find(serialized, property, out var error);
                if (prop == null) throw Bad(error);
                var actual = SerializedValues.Describe(prop)["value"];
                if (!(actual is JValue)) throw Bad("Expected a scalar property at " + property);
                if (!JToken.DeepEquals(actual, row["value"]))
                    throw new McpToolException("conflict", $"Property changed at {path} / {property}. Read it again.", 409);
            }
        }

        [McpTool("pilot_apply","Preflight and apply scene edits in one Undo group. No asset writes or saves. Dry checks bindings and existing targets, reporting deferred checks.")]
        public static JObject Apply([McpArg("plan","operations with tool, args and optional repeat, grid, components")] JObject plan,
            [McpArg("dry","Validate without applying scene changes")] bool dry = false)
        {
            if (EditorApplication.isPlayingOrWillChangePlaymode || EditorApplication.isCompiling)
                throw new McpToolException("conflict","apply requires stable Edit Mode",409);
            if (plan == null) throw Bad("Supply a plan");
            Only(plan, "operations", "scene", "expect");
            var scene = SceneManager.GetActiveScene().path;
            if (plan["scene"] != null && (string)plan["scene"] != scene)
                throw new McpToolException("conflict","Active scene has changed: " + scene,409);
            if (!(plan["operations"] is JArray list) || list.Count == 0) throw Bad("Expected operations array");
            var catalog = McpServiceManager.Instance.GetService<McpHttpServer>().GetToolCatalog(false);
            int count = 0;
            var commands = new List<(McpToolDescriptor tool, JObject args, JObject components, int repeat, int columns, double spacing)>();
            foreach (var row in list)
            {
                if (!(row is JObject op)) throw Bad("Expected operation object");
                Only(op, "tool", "args", "components", "repeat", "grid");
                string name = (string)op["tool"];
                if (!Allowed.Contains(name) || !catalog.TryGet(name, out var tool) || string.IsNullOrEmpty(tool.UndoGroup))
                    throw Bad("Use an allowed scene tool, got " + name);
                if (!(op["args"] is JObject args)) throw Bad("Expected args");
                if (args["asset_path"] != null) throw Bad("Asset writes are outside the scene Undo group");
                Only(args, tool.Parameters.Select(p => p.Name).ToArray());
                foreach (var p in tool.Parameters)
                    if (p.Required && args[p.Name] == null) throw Bad("Required argument " + p.Name);
                if (op["repeat"] != null && op["repeat"].Type != JTokenType.Integer) throw Bad("repeat must be an integer");
                int repeat = (int?)op["repeat"] ?? 1;
                if (repeat < 1 || repeat > 1000) throw Bad("repeat must be 1..1000");
                int columns = 0;
                double spacing = 1;
                if (op["grid"] != null)
                {
                    if (name != "gameobject_create" || !(op["grid"] is JObject grid) || args["position"] != null)
                        throw Bad("grid sets the position of created objects");
                    Only(grid, "columns", "spacing");
                    columns = (int?)grid["columns"] ?? 10;
                    spacing = (double?)grid["spacing"] ?? 1;
                    if (columns < 1 || !double.IsFinite(spacing)) throw Bad("Invalid grid");
                    int largestIndex = Math.Max(Math.Min(columns, repeat) - 1, (repeat - 1) / columns);
                    if (largestIndex * Math.Abs(spacing) > float.MaxValue)
                        throw Bad("Grid position exceeds the float range");
                }
                var components = op["components"] as JObject;
                if (op["components"] != null && (name != "gameobject_create" || components == null ||
                    components.Count > 16 || components.Properties().Any(p => !(p.Value is JObject))))
                    throw Bad("components is a map of component names to values on a new GameObject");
                count += repeat * (1 + (components?.Count ?? 0));
                if (count > 2000) throw Bad("At most 2000 operations including added components");
                commands.Add((tool,args,components,repeat,columns,spacing));
            }
            JObject Expand(JObject source, int i, int columns, double spacing)
            {
                var a = (JObject)source.DeepClone();
                foreach (var item in a.Descendants().OfType<JValue>())
                    if (item.Value is string text) item.Value = text.Replace("{i}", i.ToString());
                if (columns > 0) a["position"] = new JObject {
                    ["x"] = (i % columns) * spacing, ["y"] = 0, ["z"] = (i / columns) * spacing };
                return a;
            }
            CheckExpected(plan["expect"]);
            if (dry)
            {
                var preview = new Preview();
                int row = 0;
                foreach (var cmd in commands)
                {
                    for (int i = 0; i < cmd.repeat; i++)
                    {
                        try
                        {
                            var a = Expand(cmd.args, i, cmd.columns, cmd.spacing);
                            ToolInvoker.DescribePreviewArguments(cmd.tool, a);
                            preview.Check(cmd.tool.Name, a, cmd.components);
                        }
                        catch (Exception e) { throw Bad($"Operation {row}, repeat {i}: {e.GetBaseException().Message}"); }
                    }
                    row++;
                }
                return new JObject {["scene"]=scene,["planned"]=count,["dry"]=true,
                    ["validated"]="bindings_and_existing_targets",["deferredCount"]=preview.DeferredCount,["deferred"]=preview.Deferred};
            }

            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup(), done = 0;
            var paths = new JArray();
            try
            {
                foreach (var cmd in commands)
                {
                    if (CanCreateRepeated(cmd.tool, cmd.args, cmd.repeat))
                    {
                        CreateRepeated(cmd.args, cmd.components, cmd.repeat, cmd.columns, cmd.spacing, paths, ref done);
                        continue;
                    }
                    for (int i = 0; i < cmd.repeat; i++)
                    {
                        var a = Expand(cmd.args, i, cmd.columns, cmd.spacing);
                        var r = ToolInvoker.Invoke(cmd.tool,a);
                        if (r["error"] != null || (bool?)r["success"] == false) throw Bad(r.ToString());
                        done++;
                        if (paths.Count < 5 && r["path"] != null) paths.Add(r["path"]);
                        if (cmd.components == null) continue;
                        foreach (var component in cmd.components.Properties())
                        {
                            var values = (JObject)component.Value;
                            GameObjectTools.AddComponent(instanceId:(long)r["instanceId"], componentType:component.Name,
                                values:values.Count > 0 ? values : null);
                            done++;
                        }
                    }
                }
                Undo.FlushUndoRecordObjects();
                Undo.SetCurrentGroupName("UnityPilot Apply");
                Undo.CollapseUndoOperations(group);
                return new JObject {["applied"]=done,["scene"]=scene,["pathsSample"]=paths,["saved"]=false};
            }
            catch (Exception ex)
            {
                Undo.FlushUndoRecordObjects();
                Undo.RevertAllDownToGroup(group);
                throw new McpToolException("apply_failed",$"After {done} operations, reverted scene Undo group: {ex.Message}");
            }
        }
    }
}
