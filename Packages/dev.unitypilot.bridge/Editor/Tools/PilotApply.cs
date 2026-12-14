using System;
using System.Collections.Generic;
using System.Linq;
using Newtonsoft.Json.Linq;
using UnityEditor;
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

        [McpTool("pilot_apply","Preflight and apply scene edits in one Undo group. No asset writes or saves. Dry validates shape only.")]
        public static JObject Apply([McpArg("plan","operations with tool, args and optional repeat, grid, components")] JObject plan,
            [McpArg("dry","Validate command shape without running it")] bool dry = false)
        {
            if (EditorApplication.isPlayingOrWillChangePlaymode || EditorApplication.isCompiling)
                throw new McpToolException("conflict","apply requires stable Edit Mode",409);
            if (plan == null) throw Bad("Supply a plan");
            Only(plan, "operations", "scene");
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
                }
                var components = op["components"] as JObject;
                if (op["components"] != null && (name != "gameobject_create" || components == null ||
                    components.Count > 16 || components.Properties().Any(p => !(p.Value is JObject))))
                    throw Bad("components is a map of component names to values on a new GameObject");
                count += repeat * (1 + (components?.Count ?? 0));
                if (count > 2000) throw Bad("At most 2000 operations including added components");
                commands.Add((tool,args,components,repeat,columns,spacing));
            }
            if (dry) return new JObject {["scene"]=scene,["planned"]=count,["validated"]="shape",["dry"]=true};

            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup(), done = 0;
            var paths = new JArray();
            try
            {
                foreach (var cmd in commands)
                {
                    for (int i = 0; i < cmd.repeat; i++)
                    {
                        var a = (JObject)cmd.args.DeepClone();
                        foreach (var item in a.Descendants().OfType<JValue>())
                            if (item.Value is string text) item.Value = text.Replace("{i}", i.ToString());
                        if (cmd.columns > 0) a["position"] = new JObject {
                            ["x"] = (i % cmd.columns) * cmd.spacing, ["y"] = 0, ["z"] = (i / cmd.columns) * cmd.spacing };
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
