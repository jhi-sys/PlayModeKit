using System;
using System.Collections.Generic;

using Newtonsoft.Json.Linq;
using UnityEngine;
using UnityEngine.SceneManagement;

using UnityPilot.Editor.Core;

namespace UnityPilot.Editor.Handlers
{
    internal static class SceneHierarchy
    {
        public static JObject Browse(JObject parameters)
        {
            try
            {
                var nameFilter = parameters["name"]?.ToString();
                var componentFilter = parameters["component"]?.ToString();
                var tagFilter = parameters["tag"]?.ToString();
                var maxDepth = parameters["maxDepth"]?.Value<int>() ?? 5;
                var activeOnly = parameters["activeOnly"]?.Value<bool>() ?? false;
                var missingScriptsOnly = parameters["missingScripts"]?.Value<bool>() ?? false;
                var sceneIndex = parameters["sceneIndex"]?.Value<int?>();
                var objectPath = parameters["objectPath"]?.ToString();

                // A limit of zero or less means every node, which is what an omitted limit
                // becomes; offset skips that many nodes of the flattened traversal, and fields
                // is an allowlist applied to the projected keys.
                var limit = parameters["limit"]?.Value<int?>() ?? 0;
                var offset = Math.Max(0, parameters["offset"]?.Value<int>() ?? 0);
                var fieldsFilter = ListResponseBuilder.ParseFieldsParam(parameters["fields"]?.ToString());

                var since = parameters["since"]?.ToString();
                var diffing = !string.IsNullOrEmpty(since);
                var clause = parameters["where"]?.Value<string>();
                var active = parameters["active"]?.Value<bool?>();
                if (active.HasValue && (clause == null || activeOnly))
                    throw new McpToolException("invalid_params", "Use active with where and without active_only.");
                var filter = clause == null ? null : new PropertyFilter(clause, active, componentFilter, since);

                // Identity is what a diff is built on, and every reply is one a later call can
                // diff against, so the allowlist never drops it. Left out, each node would fail
                // to match itself and the comparison would report a still scene however much
                // had moved. It goes to the builder as alwaysKeep rather than into the filter,
                // so it cannot stand in for a field name the caller got wrong.

                // Two different walks describe two different sets of objects. Comparing across
                // them reports everything the narrower one leaves out as removed, which is a
                // confident wrong answer about objects that are still in the scene.
                var walk = WalkOf(nameFilter, componentFilter, tagFilter, maxDepth,
                    activeOnly, missingScriptsOnly, sceneIndex, objectPath, fieldsFilter);

                string expired = null;

                if (diffing)
                {
                    var takenUnder = SceneHierarchyBaseline.WalkOf(since);

                    if (takenUnder == null)
                    {
                        // The snapshot is gone, and a snapshot goes on every domain reload, which
                        // is every compile and every play-mode transition. The walk about to
                        // happen is the same one a fresh read would do, so refusing here would
                        // spend a round trip to be asked for a reply already in hand.
                        expired = since;
                        diffing = false;
                    }
                    else if (SceneHierarchyBaseline.IsPartial(since))
                    {
                        return new JObject
                        {
                            ["error"] = $"snapshot '{since}' covers only a page. Take a full one by reading without since, limit and offset. A scene too large to return whole narrows with 'name', 'component', 'tag', 'max_depth' or 'fields' instead: those keep the snapshot complete for what they select, where limit and offset leave it a page."
                        };
                    }
                    else if (!string.Equals(takenUnder, walk, StringComparison.Ordinal))
                    {
                        return new JObject
                        {
                            ["error"] = $"snapshot '{since}' was taken with different arguments ({takenUnder}); ask for the difference with the same ones, or read without 'since' to take a new snapshot"
                        };
                    }
                }

                // A window over the traversal cannot be diffed. The snapshot would hold one page
                // and the next call another, so an object pushed out of the window by an earlier
                // insertion would be reported as removed while it is still there.
                if (diffing && (limit > 0 || offset > 0))
                {
                    return new JObject
                    {
                        ["error"] = "'since' covers the whole filtered set and cannot be paged; drop limit and offset, or narrow with a filter instead"
                    };
                }

                var hasFilter = !string.IsNullOrEmpty(nameFilter)
                    || !string.IsNullOrEmpty(componentFilter)
                    || !string.IsNullOrEmpty(tagFilter)
                    || activeOnly
                    || missingScriptsOnly;

                var sceneCount = SceneManager.sceneCount;
                if (sceneIndex.HasValue)
                {
                    if (sceneIndex.Value < 0 || sceneIndex.Value >= sceneCount)
                    {
                        return new JObject
                        {
                            ["error"] = $"scene_index {sceneIndex.Value} out of range (0..{sceneCount - 1})"
                        };
                    }
                }

                // 1. Flatten: walk every (filtered) scene and collect node records.
                //    We walk root-first, depth-first; offset/limit apply to this
                //    flattened stream. Parent→child relations are preserved via
                //    a parent-index pointer and rebuilt into nested trees below.
                var flat = new List<FlatNode>();
                var startIndex = sceneIndex ?? 0;
                var endIndex = sceneIndex.HasValue ? sceneIndex.Value + 1 : sceneCount;

                // Counted across every root, matched or not. A filter drops the nodes it did not
                // match, and with them the only record that the walk stopped above something: a
                // reply naming nothing then reads as "it is not in the scene" rather than "the
                // walk never went that deep".
                var belowMaxDepth = 0;

                var components = new List<Component>();

                // Reserve the parent's slot in preorder. When neither it nor any descendant
                // matches, discard that slot. No intermediate tree or second/third traversal.
                bool Collect(Transform tr, int depth, int si, int parent)
                {
                    var go = tr.gameObject;
                    var count = tr.childCount;
                    int omitted = 0;
                    if (depth >= maxDepth)
                    {
                        belowMaxDepth += count;
                        omitted = count;
                        count = 0;
                    }
                    var matched = Matches(go, nameFilter, componentFilter, tagFilter, activeOnly,
                        missingScriptsOnly, components, out var component);
                    if (filter != null)
                    {
                        if (matched) filter.Consider(go, component);
                        for (int i = 0; i < count; i++) Collect(tr.GetChild(i), depth + 1, si, -1);
                        return false;
                    }
                    if (!matched && count == 0) return false;
                    var index = flat.Count;
                    flat.Add(null);
                    for (int i = 0; i < count; i++)
                        if (!Collect(tr.GetChild(i), depth + 1, si, index)) omitted++;
                    if (!matched && flat.Count == index + 1)
                    {
                        flat.RemoveAt(index);
                        return false;
                    }
                    flat[index] = new FlatNode { Go = go, SceneIndex = si, ParentIndex = parent,
                        ChildrenNotShown = omitted };
                    return true;
                }

                void Walk(Transform root, int si)
                {
                    if (hasFilter) Collect(root, 0, si, -1);
                    else CollectFlat(root, 0, maxDepth, si, -1, flat);
                }

                if (!string.IsNullOrEmpty(objectPath))
                {
                    // One branch rather than every root. Without this, the objects under a known
                    // object could only be reached by taking the whole tree and finding them in
                    // it, which on a real scene is the whole scene for the sake of one subtree.
                    var start = UnityPilot.Editor.Tools.ObjectResolve.Object(
                        objectPath, null, "object_path", null);

                    Walk(start.transform, SceneIndexOf(start.scene));
                }
                else
                {
                    for (var si = startIndex; si < endIndex; si++)
                    {
                        var scene = SceneManager.GetSceneAt(si);
                        if (!scene.isLoaded) continue;

                        foreach (var root in scene.GetRootGameObjects())
                        {
                            Walk(root.transform, si);
                        }
                    }
                }

                if (filter != null) return filter.Page(offset, limit, fieldsFilter, belowMaxDepth);

                // An unfiltered walk keeps the same number on the nodes themselves, where a
                // filtered one cannot. Totalled here either way, so the key means one thing.
                if (!hasFilter)
                {
                    foreach (var node in flat)
                    {
                        belowMaxDepth += node.ChildrenNotShown;
                    }
                }

                // 2. Apply offset/limit and project to JObjects via ListResponseBuilder.
                var total = flat.Count;
                var effectiveLimit = limit <= 0 ? int.MaxValue : limit;
                JObject page;
                projecting = flat;
                var paths = new UnityPilot.Editor.Tools.ObjectResolve.PathBatch();
                var fields = fieldsFilter == null ? null : new HashSet<string>(fieldsFilter, StringComparer.Ordinal);
                if (hasFilter && string.IsNullOrEmpty(objectPath) && (fields == null || fields.Contains("path")))
                {
                    int end = (int)Math.Min((long)offset + effectiveLimit, total);
                    for (int i = offset; i < end; i++)
                        if (flat[i].ParentIndex < 0) paths.IncludeRoot(flat[i].Go.name);
                    // A page can start inside a tree. Its root may be above the page.
                    if (offset > 0 && offset < end && flat[offset].ParentIndex >= 0)
                        paths.IncludeRoot(flat[offset].Go.transform.root.name);
                }
                try
                {
                    page = ListResponseBuilder.Build(
                        flat,
                        offset,
                        effectiveLimit,
                        node => ProjectFlatNode(node, paths, fields),
                        fieldsFilter,
                        AlwaysKept
                    );
                }
                finally
                {
                    projecting = null;
                }

                if (diffing)
                {
                    return Changes(since, walk, page, total, belowMaxDepth);
                }

                // A snapshot of what is about to be described, named so the next call can ask
                // for the difference from it. Taken before the page is re-nested, because the
                // rebuild moves the nodes into the tree, and before the two keys below are
                // dropped, because a comparison has to see everything that can change.
                var snapshotId = SceneHierarchyBaseline.Remember(walk, Peek(page),
                    partial: offset > 0 || page["truncated"].Value<bool>());

                // The tree says both of these already: `scenes` groups by scene and `children`
                // names the parent. Carried per node they were 40% of the response.
                DropWhatTheTreeAlreadySays(page);

                // 3. Rebuild the scenes[] structure from the page, preserving
                //    parent→children where both ends survived the paging window.
                var scenes = RebuildScenesFromPage(flat, offset, page, total);

                var result = new JObject
                {
                    ["snapshotId"] = snapshotId,
                    ["scenes"] = scenes,
                    ["sceneCount"] = endIndex - startIndex,
                    ["total"] = total,
                    // `truncated`/`next` are kept at top level for the envelope
                    // writer to hoist onto the outer envelope.
                    ["truncated"] = page["truncated"],
                    ["next"] = page["next"]
                };

                if (belowMaxDepth > 0)
                {
                    result["belowMaxDepth"] = belowMaxDepth;
                }

                if (expired != null)
                {
                    // Why this is a tree when a difference was asked for. Without it the reply
                    // reads as the caller having forgotten to pass 'since'.
                    result["sinceExpired"] = expired;
                }

                return result;
            }
            catch (McpToolException)
            {
                // A refusal answers the request. Folded into the failure below it reads as the
                // Editor being unreadable, and a caller retries rather than correcting what it
                // sent.
                throw;
            }
            catch (Exception e)
            {
                return new JObject { ["error"] = $"Failed to browse scene hierarchy: {e.Message}" };
            }
        }

        /// <summary>
        /// The page as a diff against the snapshot the caller named. Flat rather than nested: a
        /// diff is a list of what moved, and nesting it would carry back the parents that did
        /// not move, which is the cost this mode exists to avoid.
        /// </summary>
        private static JObject Changes(string since, string walk, JObject page, int total, int belowMaxDepth)
        {
            var nodes = Detach(page);
            var diff = SceneHierarchyBaseline.CompareWith(since, walk, nodes, out var snapshotId);

            if (diff == null)
            {
                return new JObject
                {
                    ["error"] = $"no snapshot '{since}'. It expired, or the Editor reloaded its scripts since it was taken; read without 'since' to take a new one."
                };
            }

            var answer = new JObject
            {
                ["snapshotId"] = snapshotId,
                ["since"] = since,
                ["added"] = diff.Added,
                ["changed"] = diff.Changed,
                ["removed"] = diff.Removed,
                ["unchanged"] = diff.Unchanged,
                ["total"] = total,
                ["truncated"] = page["truncated"],
                ["next"] = page["next"],
            };

            if (belowMaxDepth > 0)
            {
                answer["belowMaxDepth"] = belowMaxDepth;
            }

            return answer;
        }

        /// <summary>
        /// What a snapshot covers, so a later call can be told it is asking about a different
        /// set of objects rather than being handed a diff between two of them.
        /// </summary>
        private static string WalkOf(
            string name, string component, string tag, int maxDepth,
            bool activeOnly, bool missingScriptsOnly, int? sceneIndex, string objectPath,
            string[] fields)
        {
            var joined = fields == null ? string.Empty : string.Join(",", fields);
            return $"name={name}|component={component}|tag={tag}|maxDepth={maxDepth}" +
                   $"|activeOnly={activeOnly}|missingScripts={missingScriptsOnly}" +
                   $"|sceneIndex={sceneIndex}|objectPath={objectPath}|fields={joined}";
        }

        /// <summary>Which open scene this one is, so a subtree reports the index its nodes carry.</summary>
        private static int SceneIndexOf(Scene scene)
        {
            for (var i = 0; i < SceneManager.sceneCount; i++)
            {
                if (SceneManager.GetSceneAt(i) == scene)
                {
                    return i;
                }
            }

            return 0;
        }

        /// <summary>
        /// Removes the keys a nested reply does not need. They stay in the snapshot, so a later
        /// diff still notices a root moving between two open scenes or a node changing parent
        /// without changing its path.
        /// </summary>
        private static void DropWhatTheTreeAlreadySays(JObject page)
        {
            var items = page["items"] as JArray;
            if (items == null)
            {
                return;
            }

            foreach (var item in items)
            {
                var node = (JObject)item;
                node.Remove("parentInstanceId");
                node.Remove("scene");
            }
        }

        /// <summary>The page's nodes, left where they are: the tree rebuild still needs them.</summary>
        private static List<JObject> Peek(JObject page)
        {
            var nodes = new List<JObject>();
            var items = page["items"] as JArray;

            if (items != null)
            {
                foreach (var item in items)
                {
                    nodes.Add((JObject)item);
                }
            }

            return nodes;
        }

        /// <summary>
        /// The page's nodes, off the array that owns them. Newtonsoft copies a token that already
        /// belongs to a container when it is added to a second one, so leaving them parented
        /// would put copies into the response.
        /// </summary>
        private static List<JObject> Detach(JObject page)
        {
            var nodes = new List<JObject>();
            var items = page["items"] as JArray;

            if (items == null)
            {
                return nodes;
            }

            foreach (var item in items)
            {
                nodes.Add((JObject)item);
            }

            items.RemoveAll();
            return nodes;
        }

        private sealed class FlatNode
        {
            public GameObject Go;
            public int SceneIndex;
            public int ParentIndex; // index into the flat list, or -1 for roots.

            /// <summary>Children a filter or 'max_depth' kept out of the reply.</summary>
            /// <remarks>
            /// A parent returned with no children at all reads as a leaf: asking for "Platform"
            /// answered with Platforms and nothing under it, and the caller fetched the whole
            /// scene rather than the three plates it was after. 'max_depth' ends a walk the same
            /// way, and carries a default, so it does that to a caller who never named it.
            /// </remarks>
            public int ChildrenNotShown;
        }

        private static void CollectFlat(
            Transform transform,
            int depth,
            int maxDepth,
            int sceneIndex,
            int parentIndex,
            List<FlatNode> flat)
        {
            var myIndex = flat.Count;
            var mine = new FlatNode
            {
                Go = transform.gameObject,
                SceneIndex = sceneIndex,
                ParentIndex = parentIndex
            };

            flat.Add(mine);

            if (depth >= maxDepth)
            {
                mine.ChildrenNotShown = transform.childCount;
                return;
            }

            for (var i = 0; i < transform.childCount; i++)
            {
                CollectFlat(transform.GetChild(i), depth + 1, maxDepth, sceneIndex, myIndex, flat);
            }
        }

        /// <summary>Kept on every node however the caller narrows the reply.</summary>
        /// <remarks>
        /// Identity is what a diff is built on, and completeness is what tells a caller whether
        /// it has the whole branch. Neither is a property of the object, so narrowing the reply
        /// cannot be a reason to lose them; a walk narrowed for size is exactly the one whose
        /// nodes would otherwise read as leaves.
        /// <para>
        /// Not <c>[ThreadStatic]</c>: an initialiser on such a field runs only on the thread that
        /// first touched the class, and this is read from the Editor's main thread, where it would
        /// be null.
        /// </para>
        /// </remarks>
        private static readonly string[] AlwaysKept = { "instanceId", "childrenNotShown" };

        /// <summary>
        /// The flat list the current page is being projected from. <see cref="ProjectFlatNode"/>
        /// needs it to name a node's parent, and the projector signature takes one node.
        /// </summary>
        [ThreadStatic]
        private static List<FlatNode> projecting;

        private static JObject ProjectFlatNode(FlatNode n, Tools.ObjectResolve.PathBatch paths,
            HashSet<string> fields)
        {
            // Skip Unity boundary crossings for unrequested fields. The order of included
            // keys must be stable because snapshots compare the serialized projection.
            bool Wants(string name) => fields == null || fields.Contains(name);
            var go = n.Go;
            var node = new JObject();
            if (Wants("name")) node["name"] = go.name;
            if (Wants("path")) node["path"] = paths.PathOf(go);
            node["instanceId"] = EntityIdCompat.WireIdOf(go);
            if (Wants("siblingIndex")) node["siblingIndex"] = go.transform.GetSiblingIndex();
            if (Wants("parentInstanceId"))
                node["parentInstanceId"] = n.ParentIndex >= 0 && projecting != null
                    ? EntityIdCompat.WireIdOf(projecting[n.ParentIndex].Go) : JValue.CreateNull();
            if (Wants("scene")) node["scene"] = SceneManager.GetSceneAt(n.SceneIndex).path;
            if (Wants("active") && !go.activeSelf) node["active"] = false;
            if (Wants("tag"))
            {
                string tag = go.tag;
                if (tag != "Untagged") node["tag"] = tag;
            }
            if (Wants("layer"))
            {
                string layer = LayerMask.LayerToName(go.layer);
                if (string.IsNullOrEmpty(layer)) node["layer"] = go.layer;
                else if (layer != "Default") node["layer"] = layer;
            }
            int missing = 0;
            if (Wants("components") || Wants("missingScripts"))
                node["components"] = GetComponentNames(go, out missing);
            if (n.ChildrenNotShown > 0) node["childrenNotShown"] = n.ChildrenNotShown;
            if (missing > 0) node["missingScripts"] = missing;
            return node;
        }

        private static JArray RebuildScenesFromPage(
            List<FlatNode> flat,
            int offset,
            JObject page,
            int total)
        {
            var items = page["items"] as JArray;
            if (items == null) return new JArray();

            // Newtonsoft copies a token that already belongs to a container when it is added
            // to a second one, so the page items must be detached from `page["items"]` before
            // they are assembled into scene trees. Assembling them while they are still
            // parented puts copies into the response, and the `children` writes below then
            // land on the originals nobody reads, which flattens the whole tree.
            var paged = new JObject[items.Count];
            for (var i = 0; i < items.Count; i++)
            {
                paged[i] = (JObject)items[i];
            }
            items.RemoveAll();

            // Project paged items to (flatIndex, JObject) pairs.
            var windowStart = offset;
            var windowEnd = Math.Min(offset + paged.Length, total);

            // Map flatIndex → its JObject within the page window.
            var pageByFlatIndex = new Dictionary<int, JObject>(paged.Length);
            for (var i = 0; i < paged.Length; i++)
            {
                pageByFlatIndex[windowStart + i] = paged[i];
            }

            // Group paged nodes by sceneIndex.
            var sceneBuckets = new Dictionary<int, List<int>>();
            for (var i = windowStart; i < windowEnd; i++)
            {
                var node = flat[i];
                if (!sceneBuckets.TryGetValue(node.SceneIndex, out var bucket))
                {
                    bucket = new List<int>();
                    sceneBuckets[node.SceneIndex] = bucket;
                }
                bucket.Add(i);
            }

            var scenes = new JArray();
            foreach (var kv in sceneBuckets)
            {
                var scene = SceneManager.GetSceneAt(kv.Key);

                // Build a lookup of children lists inside the window.
                var childrenOf = new Dictionary<int, JArray>();
                var topLevel = new JArray();

                foreach (var idx in kv.Value)
                {
                    var node = flat[idx];
                    var obj = pageByFlatIndex[idx];

                    if (node.ParentIndex >= windowStart && node.ParentIndex < windowEnd)
                    {
                        if (!childrenOf.TryGetValue(node.ParentIndex, out var arr))
                        {
                            arr = new JArray();
                            childrenOf[node.ParentIndex] = arr;
                        }
                        arr.Add(obj);
                    }
                    else
                    {
                        // Parent is outside the current page → promote to top level.
                        topLevel.Add(obj);
                    }
                }

                // Attach children to their parents.
                foreach (var pair in childrenOf)
                {
                    var parentObj = pageByFlatIndex[pair.Key];
                    parentObj["children"] = pair.Value;
                }

                scenes.Add(new JObject
                {
                    ["name"] = scene.name,
                    ["gameObjects"] = topLevel
                });
            }

            return scenes;
        }

        /// <summary>What a component whose script Unity cannot resolve is called in a reply.</summary>
        internal const string MissingScript = "<missing script>";

        private static bool Matches(GameObject go, string name, string component, string tag,
            bool activeOnly, bool missingOnly, List<Component> buffer, out Component target)
        {
            target = null;
            if (activeOnly && !go.activeSelf || !string.IsNullOrEmpty(name) &&
                go.name.IndexOf(name, StringComparison.OrdinalIgnoreCase) < 0) return false;
            if (missingOnly || !string.IsNullOrEmpty(component))
            {
                go.GetComponents(buffer);
                bool missing = false;
                foreach (var item in buffer)
                {
                    if (item == null) missing = true;
                    else if (target == null && item.GetType().Name == component) target = item;
                }
                if (missingOnly && !missing || !string.IsNullOrEmpty(component) && target == null)
                    return false;
            }
            return string.IsNullOrEmpty(tag) || go.CompareTag(tag);
        }

        private static JArray GetComponentNames(GameObject go, out int missing)
        {
            var arr = new JArray();
            missing = 0;
            foreach (var comp in go.GetComponents<Component>())
            {
                // A component that reads as null is a MonoBehaviour whose script Unity cannot
                // resolve: the class was renamed, or the package that declared it was removed.
                // Naming it is the difference between an agent explaining a broken avatar and
                // reporting a null it cannot account for.
                arr.Add(comp != null ? comp.GetType().Name : MissingScript);
                if (comp == null) missing++;
            }
            return arr;
        }
    }
}
