using System;
using Newtonsoft.Json.Linq;
using UnityPilot.Editor.Core;
using UnityPilot.Editor.Core.Attributes;

namespace UnityPilot.Editor.Tools
{
    internal static class PilotTools
    {
        [McpTool("pilot_monitor","Run a bounded real-time observation or fetch its journal. Prefer playmodekit run/watch.")]
        public static JObject Monitor(
            [McpArg("action","arm, start, events, poll, report or cancel")] string action,
            [McpArg("plan","Scenario JSON")] JObject plan = null,
            [McpArg("session","Only operate on this observation")] string session = null,
            [McpArg("after","Exclusive event cursor")] long after = 0,
            [McpArg("limit","Event limit")] int limit = 100,
            [McpArg("stream","Include event deltas")] bool stream = false)
        {
            try { return Observer.Command(action,plan,session,after,limit,stream); }
            catch (Exception e) { throw new McpToolException("invalid_params",e.Message); }
        }
    }
}
