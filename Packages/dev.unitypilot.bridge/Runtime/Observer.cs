using System;
using System.IO;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using UnityEngine;
#if UNITY_EDITOR
using UnityEditor;
#endif

namespace UnityPilot
{
    public static class Observer
    {
        private const string Key = "UnityPilot.PendingScenario";
        private static Scenario active;
        private static PilotDriver driver;
#if !UNITY_EDITOR
        private static string output;
        private static StreamWriter eventFile;
        private static long sent, streamLost;
        private static double nextSend;
#endif
        private static bool completed;
        public static event Action<string> Input;
        public static Action<string> ClickHandler;
        public static bool FailedAndPaused => completed && active != null && active.PauseOnFail &&
            active.Report != null && (bool?)active.Report["passed"] == false;
        public static bool Recording => active != null && active.Running;

        // Call on the game thread, e.g. after awarding a reward.
        public static void Mark(string name, string value = null)
        {
            if (Recording) active.Mark(name, value);
        }

        internal static void Send(string action)
        {
            if (Input == null) throw new InvalidOperationException("No UnityPilot.Observer.Input handler registered");
            Input(action);
        }
        internal static void Click(string path)
        {
            if (ClickHandler == null) throw new InvalidOperationException("No click handler. uGUI click needs Editor + uGUI.");
            ClickHandler(path);
        }
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.SubsystemRegistration)]
        private static void Reset()
        {
            if (active != null) active.Log.Detach();
            active = null;
            driver = null;
            Input = null;
#if !UNITY_EDITOR
            output = null;
            sent = streamLost = 0;
            nextSend = 0;
            eventFile = null;
#endif
            completed = false;
        }
        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
        private static void Boot()
        {
#if UNITY_EDITOR
            string raw = SessionState.GetString(Key, "");
            if (raw.Length == 0) return;
            SessionState.EraseString(Key);
            var pending = JObject.Parse(raw);
            Start((JObject)pending["plan"], (string)pending["id"]);
#else
            if (!Debug.isDebugBuild) return;
            var args = Environment.GetCommandLineArgs();
            int i = Array.IndexOf(args, "-pilotPlan"), j = Array.IndexOf(args, "-pilotReport");
            if (i < 0 || i + 1 >= args.Length || j < 0 || j + 1 >= args.Length) return;
            output = args[j+1];
            try
            {
                Start(JObject.Parse(File.ReadAllText(args[i+1])), Guid.NewGuid().ToString("N"));
                if (Array.IndexOf(args,"-pilotStream") >= 0)
                    eventFile = new StreamWriter(output + ".ndjson", false, new System.Text.UTF8Encoding(false)) { AutoFlush = true };
            }
            catch (Exception e)
            {
                SaveAndExit(new JObject { ["passed"] = false, ["reason"] = e.Message });
            }
#endif
        }
        private static void Start(JObject plan, string id)
        {
            active = new Scenario(plan, id);
            completed = false;
            active.Log.Attach();
            if (!driver)
            {
                var go = new GameObject("PlayModeKit Observer") { hideFlags = HideFlags.HideAndDontSave };
                UnityEngine.Object.DontDestroyOnLoad(go);
                driver = go.AddComponent<PilotDriver>();
            }
            driver.enabled = true;
        }
        internal static void Shutdown()
        {
            active?.Finish("Play ended before scenario completion");
            driver = null;
        }
        internal static void Tick()
        {
            if (active == null || completed) return;
            active.Tick();
#if !UNITY_EDITOR
            if (eventFile != null && (!active.Running || active.Log.Seconds >= nextSend))
            {
                nextSend = active.Log.Seconds + 0.1;
                try
                {
                    if (active.Log.Cursor > sent)
                    {
                        var delta = active.Log.Events(sent,4096);
                        if (eventFile.BaseStream.Position > 64L*1024*1024) throw new IOException("64 MiB event stream limit");
                        eventFile.WriteLine(delta.ToString(Formatting.None));
                        streamLost += (long)delta["lost"];
                        sent = active.Log.Cursor;
                    }
                }
                catch (Exception e)
                {
                    active.Finish("Stream failed");
                    active.Report["streamError"] = e.Message;
                    active.Report["passed"] = false;
                }
            }
#endif
            if (active.Running) return;
            completed = true;
            if (driver) driver.enabled = false;
#if UNITY_EDITOR
            if (active.PauseOnFail && !(bool)active.Report["passed"]) EditorApplication.isPaused = true;
#else
            if (output != null)
            {
                if (eventFile != null)
                {
                    active.Report["evidence"]["streamLost"] = streamLost;
                    active.Report["evidence"]["streamComplete"] = streamLost == 0 && active.Report["streamError"] == null;
                }
                SaveAndExit(active.Report);
            }
#endif
        }
#if !UNITY_EDITOR
        private static void SaveAndExit(JObject result)
        {
            try
            {
                eventFile?.Dispose();
                File.WriteAllText(output, result.ToString(Formatting.None));
                Application.Quit((bool)result["passed"] ? 0 : 1);
            }
            catch (Exception e) { Debug.LogException(e); Application.Quit(2); }
        }
#endif
#if UNITY_EDITOR
        public static JObject Command(string action, JObject plan, string session, long after, int limit, bool stream)
        {
            if (action == "arm" || action == "start")
            {
                if (Recording) throw new ArgumentException("A scenario is running");
                if ((action == "arm") == EditorApplication.isPlaying || EditorApplication.isPlayingOrWillChangePlaymode != EditorApplication.isPlaying)
                    throw new ArgumentException("arm in Edit Mode or start in Play Mode");
                var id = Guid.NewGuid().ToString("N");
                plan ??= new JObject();
                if (action == "arm")
                {
                    if (SessionState.GetString(Key, "").Length > 0) throw new ArgumentException("A plan is armed. Cancel it first.");
                    _ = new Scenario(plan, id);
                    SessionState.SetString(Key, new JObject { ["id"] = id, ["plan"] = plan }.ToString(Formatting.None));
                }
                else Start(plan, id);
                return new JObject { ["id"] = id };
            }
            if (action == "cancel")
            {
                var raw = SessionState.GetString(Key, "");
                string id = raw.Length == 0 ? null : (string)JObject.Parse(raw)["id"];
                if (id != null && (session == null || id == session))
                    SessionState.EraseString(Key);
                else if (Recording && (session == null || active.Id == session))
                {
                    id = active.Id;
                    active.Finish("Cancelled");
                }
                else id = null;
                return new JObject { ["cancelled"] = id != null, ["id"] = id };
            }
            if (active == null || (session != null && active.Id != session)) throw new ArgumentException("No matching session. Play stopped, reloaded or was never armed.");
            if (action == "report" && !active.Running) return active.Report;
            if (action != "report" && action != "events" && action != "poll") throw new ArgumentException("Use arm, start, poll, report, events or cancel");
            var result = action == "events" || stream ? active.Log.Events(after, limit) : new JObject();
            result["id"] = active.Id;
            result["running"] = active.Running;
            result["errors"] = active.Log.Errors;
            return result;
        }
#endif
    }
}
