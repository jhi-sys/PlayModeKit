using System;
using System.Linq;
using System.Collections.Generic;
using Newtonsoft.Json.Linq;
using UnityEngine;

namespace UnityPilot
{
    internal sealed class Scenario
    {
        private readonly Dictionary<string, Probe> probes = new Dictionary<string, Probe>();
        private readonly Dictionary<string, object> recorded = new Dictionary<string, object>();
        private long eventCursor;
        private readonly JObject[] steps, guards;
        private readonly JArray passedSteps = new JArray();
        private readonly string failOn;
        private readonly double duration, sampleInterval, maxP95, minFps;
        private readonly double[] frames = new double[8192];
        private double lastTime = -1, stepStart, next, sumMs, worstMs, clockStart;
        private readonly int warmup;
        private int warmed;
        private int step, samples, frameCount;
        private string reason;
        private int? failedStep;
        private JObject failedGuard;
        private static int Integer(JToken x, int fallback, int min, int max)
        {
            if (x != null && x.Type != JTokenType.Integer) throw new ArgumentException("Expected an integer at " + x.Path);
            return (int)Number(x, fallback, min, max);
        }
        public readonly Journal Log;
        public readonly string Id;
        public readonly bool PauseOnFail;
        public bool Running { get; private set; } = true;
        public JObject Report { get; private set; }

        static void Keys(JObject x, params string[] keys)
        {
            foreach (var p in x.Properties())
                if (!keys.Contains(p.Name)) throw new ArgumentException("Unknown option " + p.Name);
        }
        static double Number(JToken x, double fallback, double min = 0, double max = 86400)
        {
            if (x == null) return fallback;
            if ((x.Type != JTokenType.Float && x.Type != JTokenType.Integer) || !double.IsFinite((double)x) ||
                (double)x < min || (double)x > max) throw new ArgumentException("Invalid number for " + x.Path);
            return (double)x;
        }
        static JObject[] ListOf(JToken list)
        {
            if (list == null) return Array.Empty<JObject>();
            if (!(list is JArray a) || a.Count > 256 || a.Any(x => !(x is JObject))) throw new ArgumentException("Expected <=256 step objects");
            return a.Cast<JObject>().ToArray();
        }
        public Scenario(JObject plan, string id)
        {
            Id = id;
            Keys(plan,"watch","steps","always","seconds","warmupFrames","sampleHz","failOn","pauseOnFail","history","maxP95Ms","minFps");
            warmup = Integer(plan["warmupFrames"], 0, 0, 600);
            duration = Number(plan["seconds"], 5, 0.01);
            double rate = Number(plan["sampleHz"], 0, 0, 1000);
            sampleInterval = rate > 0 ? 1.0 / rate : 0;
            maxP95 = Number(plan["maxP95Ms"], 0);
            minFps = Number(plan["minFps"], 0);
            if (plan["pauseOnFail"] != null && plan["pauseOnFail"].Type != JTokenType.Boolean) throw new ArgumentException("pauseOnFail must be boolean");
            PauseOnFail = (bool?)plan["pauseOnFail"] ?? false;
            failOn = (string)plan["failOn"] ?? "error";
            if (failOn != "error" && failOn != "warning" && failOn != "none") throw new ArgumentException("failOn: error, warning or none");
            Log = new Journal(Integer(plan["history"], 512, 24, 4096));
            var watch = plan["watch"] ?? new JObject();
            if (!(watch is JObject obj) || obj.Count > 32) throw new ArgumentException("watch expects up to 32 named probes");
            foreach (var p in obj.Properties())
            {
                if (string.IsNullOrWhiteSpace(p.Name)) throw new ArgumentException("Missing watch name");
                probes.Add(p.Name, new Probe((string)p.Value));
            }
            steps = ListOf(plan["steps"]);
            guards = ListOf(plan["always"]);
            var names = new HashSet<string>();
            foreach (var g in guards.Concat(steps))
            {
                var guard = guards.Contains(g);
                if (g["expect"] != null)
                {
                    Keys(g,"expect","op","value","within");
                    if (!probes.ContainsKey((string)g["expect"])) throw new ArgumentException("Unknown probe " + g["expect"]);
                    var op = (string)g["op"] ?? "==";
                    if (!new[]{"==","!=",">","<",">=","<="}.Contains(op) || g["value"] == null)
                        throw new ArgumentException("Expected op and value");
                    if (g["value"] is JObject from)
                    {
                        Keys(from, "from","add");
                        if (!names.Contains((string)from["from"])) throw new ArgumentException("Reference a preceding record step");
                        Number(from["add"],0,-1e12,1e12);
                    }
                    else if (!(g["value"] is JValue)) throw new ArgumentException("Use scalar comparisons");
                    if (guard && g["within"] != null) throw new ArgumentException("always has no timeout");
                }
                else if (guard) throw new ArgumentException("always entries require expect");
                else if (g["wait"] != null) { Keys(g,"wait"); Number(g["wait"],0); }
                else if (g["record"] != null)
                {
                    Keys(g,"record","as","within");
                    if (!probes.ContainsKey((string)g["record"]) || string.IsNullOrWhiteSpace((string)g["as"]) ||
                        !names.Add((string)g["as"])) throw new ArgumentException("record needs a probe and a unique as name");
                }
                else if (g["event"] != null)
                {
                    Keys(g,"event","within");
                    if (g["event"].Type != JTokenType.String || string.IsNullOrWhiteSpace((string)g["event"]))
                        throw new ArgumentException("Expected event name");
                }
                else if (g["send"] != null || g["click"] != null)
                {
                    var key = g["send"] == null ? "click" : "send";
                    Keys(g, key);
                    if (g[key].Type != JTokenType.String || string.IsNullOrWhiteSpace((string)g[key]))
                        throw new ArgumentException("Expected a non-empty string for " + key);
                }
                else throw new ArgumentException("Unknown step");
                Number(g["within"],duration);
            }
        }

        public void Mark(string name, string value)
        {
            Log.Record("event", name, value);
        }
        private static bool Numeric(object value) => value is float or double or int or long or uint or byte
            or short or sbyte or ushort or ulong or decimal or System.Numerics.BigInteger;
        private static decimal Exact(object value) => value is System.Numerics.BigInteger big
            ? (decimal)big : Convert.ToDecimal(value);
        private static double Real(object value)
        {
            if (value is double || value is float) return Convert.ToDouble(value);
            decimal n = Exact(value);
            if (n < -9007199254740991m || n > 9007199254740991m)
                throw new ArgumentException("Cannot mix a large integer with a floating point value");
            return (double)n;
        }

        private bool Check(JObject rule)
        {
            var probe = probes[(string)rule["expect"]];
            if (!probe.Ready) return false;
            var actual = probe.Last;
            var op = (string)rule["op"] ?? "==";
            object wanted;
            if (rule["value"] is JObject reference)
            {
                wanted = recorded[(string)reference["from"]];
                if (reference["add"] is JValue offset)
                {
                    if (!Numeric(wanted)) throw new ArgumentException("add requires a number");
                    if (wanted is float or double || offset.Type == JTokenType.Float)
                        wanted = Real(wanted) + Real(offset.Value);
                    else wanted = Exact(wanted) + Exact(offset.Value);
                }
            }
            else wanted = ((JValue)rule["value"]).Value;
            if (Numeric(actual) && Numeric(wanted))
            {
                int cmp = actual is float or double || wanted is float or double
                    ? Real(actual).CompareTo(Real(wanted)) : Exact(actual).CompareTo(Exact(wanted));
                return op switch { "==" => cmp == 0, "!=" => cmp != 0, ">" => cmp > 0,
                    "<" => cmp < 0, ">=" => cmp >= 0, _ => cmp <= 0 };
            }
            if (op != "==" && op != "!=") throw new ArgumentException("Order requires two numbers");
            if (actual != null && wanted != null && actual.GetType() != wanted.GetType())
                throw new ArgumentException("Different types in comparison for " + rule["expect"]);
            return op == "==" ? Equals(actual, wanted) : !Equals(actual, wanted);
        }
        private bool Advance(JObject s, double now)
        {
            if (s["wait"] != null) return Math.Min(now, duration) - stepStart >= (double)s["wait"];
            // Include synchronous callbacks in the action, never a stale event before it.
            if (s["send"] != null || s["click"] != null) eventCursor = Log.Cursor;
            if (s["send"] != null) { Observer.Send((string)s["send"]); return true; }
            if (s["click"] != null) { Observer.Click((string)s["click"]); return true; }
            double deadline = Math.Min(duration, stepStart + ((double?)s["within"] ?? duration));
            if (s["event"] != null && Log.ConsumeEvent((string)s["event"], ref eventCursor, clockStart + deadline))
                return true;
            if (now > deadline) throw new Exception($"Step {step} deadline missed");
            if (s["event"] != null) return false;
            if (s["expect"] != null) return Check(s);
            var p = probes[(string)s["record"]];
            if (!p.Ready) return false;
            recorded.Add((string)s["as"], p.Last);
            return true;
        }
        private string CheckLogs()
        {
            if (Log.Dropped > 0) return "Log buffer overflow";
            if (failOn != "none" && Log.Errors > 0) return "Runtime error";
            if (failOn == "warning" && Log.Warnings > 0) return "Runtime warning";
            return null;
        }

        public void Tick()
        {
            if (!Running) return;
            Log.Drain();
            var error = CheckLogs();
            if (error != null) { Finish(error); return; }
            // Capture all logs from scene startup. Exclude optional load frames from timing only.
            if (warmed < warmup) { warmed++; return; }
            if (lastTime < 0) clockStart = Log.Seconds;
            double now = Log.Seconds - clockStart;
            if (lastTime >= 0)
            {
                double ms = (now - lastTime) * 1000;
                sumMs += ms;
                worstMs = Math.Max(ms, worstMs);
                frames[frameCount++ % frames.Length] = ms;
            }
            lastTime = now;
            try
            {
                bool sample = now >= next || now >= duration;
                if (sample)
                {
                    next = now + sampleInterval;
                    samples++;
                    foreach (var pair in probes)
                        if (pair.Value.Sample()) Log.Record("change", pair.Key, pair.Value.Last);
                    foreach (var g in guards)
                        if (!Check(g)) { failedGuard = g; Finish("Invariant failed: " + g["expect"]); return; }
                }
                // Only event timestamps and waits can prove a condition between samples.
                if (step < steps.Length)
                {
                    var current = steps[step];
                    bool timed = current["event"] != null || current["wait"] != null;
                    if (timed || (sample && now <= duration))
                    {
                        failedStep = step;
                        if (Advance(current, now))
                        {
                            passedSteps.Add(new JObject { ["index"] = step, ["frame"] = Time.frameCount, ["t"] = Math.Round(now, 5) });
                            step++;
                            stepStart = now;
                        }
                        failedStep = null;
                    }
                }
                if (now >= duration)
                {
                    if (step < steps.Length) failedStep = step;
                    Finish(step < steps.Length ? $"Unfinished step {step}" : null);
                }
            }
            catch (Exception e) { Finish(e.GetBaseException().Message); }
        }
        public void Finish(string failure)
        {
            if (!Running) return;
            Running = false;
            Log.Detach();
            Log.Drain(int.MaxValue);
            reason = failure ?? CheckLogs();
            var sorted = frames.Take(Math.Min(frameCount, frames.Length)).ToArray();
            Array.Sort(sorted);
            double p95 = sorted.Length > 0 ? sorted[(int)Math.Ceiling(sorted.Length * 0.95) - 1] : 0;
            double fps = sumMs > 0 ? 1000 * frameCount / sumMs : 0;
            double p99 = sorted.Length > 0 ? sorted[(int)Math.Ceiling(sorted.Length * 0.99) - 1] : 0;
            if (reason == null && (minFps > fps || (maxP95 > 0 && (p95 > maxP95 || sorted.Length == 0)))) reason = "Performance budget exceeded";
            var values = new JObject();
            var clipped = new JObject();
            foreach (var p in probes)
            {
                if (!p.Value.Ready) reason ??= p.Value.Issue ?? "Unresolved probe " + p.Key;
                if (p.Value.Ready && p.Value.Last is string text && text.Length > 512) clipped[p.Key] = text.Length;
                values[p.Key] = p.Value.Ready ? new JValue(Journal.Export(p.Value.Last)) : new JObject { ["error"] = p.Value.Issue };
            }
            Report = new JObject {
                ["id"] = Id, ["passed"] = reason == null, ["reason"] = reason, ["elapsed"] = Math.Round(Log.Seconds, 5),
                ["samples"] = samples, ["warmupFrames"] = warmed, ["measuredSeconds"] = Math.Round(Math.Max(0,lastTime),5), ["values"] = values, ["steps"] = passedSteps,
                ["nextStep"] = step < steps.Length ? steps[step] : null,
                ["failedStep"] = failedStep.HasValue ? new JValue(failedStep.Value) : JValue.CreateNull(),
                ["coverage"] = guards.Length > 0 || steps.Any(s => s["expect"] != null || s["event"] != null)
                    ? "scenario" : "observation",
                ["stepCount"] = steps.Length, ["guardCount"] = guards.Length,
                ["performance"] = new JObject { ["intervals"] = frameCount, ["fps"] = Math.Round(fps, 2),
                    ["worstMs"] = Math.Round(worstMs, 3), ["p95Ms"] = Math.Round(p95, 3), ["p99Ms"] = Math.Round(p99, 3), ["window"] = sorted.Length },
                ["journal"] = Log.Summary(), ["valueLengths"] = clipped, ["failedGuard"] = failedGuard,
                ["evidence"] = new JObject {
                    ["streamLost"] = JValue.CreateNull(), ["streamComplete"] = JValue.CreateNull(),
                    ["droppedLogs"] = Log.Dropped, ["historyOverwritten"] = Math.Max(0, Log.Cursor - (long)Log.Capacity)
                }
            };
        }
    }
}
