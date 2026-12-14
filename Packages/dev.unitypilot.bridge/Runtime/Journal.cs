using System;
using System.Collections.Generic;
using System.Threading;
using Newtonsoft.Json.Linq;
using UnityEngine;
using Clock = System.Diagnostics.Stopwatch;

namespace UnityPilot
{
    // Worker threads only touch the bounded queue, immutable strings and the monotonic clock.
    internal sealed class Journal
    {
        private struct Entry
        {
            public long Ticks;
            public string Text, Stack, Kind;
            public int Frame;
        }
        private readonly Queue<Entry> queue = new Queue<Entry>();
        private readonly JObject[] ring;
        private readonly Dictionary<(string,string,string),JObject> groups = new Dictionary<(string,string,string),JObject>();
        private readonly long origin = Clock.GetTimestamp();
        private readonly int main = Thread.CurrentThread.ManagedThreadId;
        private int dropped, errors, warnings, ungrouped;
        private bool closed;
        public long Cursor { get; private set; }
        public int Dropped => Volatile.Read(ref dropped);
        public int Errors => errors;
        public int Warnings => warnings;
        public double Seconds => (Clock.GetTimestamp() - origin) / (double)Clock.Frequency;

        public Journal(int capacity) { ring = new JObject[capacity]; }
        private static string Clip(string s, int n) => s?.Length > n ? s.Substring(0, n) : s;
        private void OnLog(string text, string stack, LogType type)
        {
            lock (queue)
            {
                if (closed) return;
                if (queue.Count >= 1024) { dropped++; return; }
                queue.Enqueue(new Entry {
                    Ticks = Clock.GetTimestamp(), Kind = type.ToString(),
                    Text = Clip(text, 1024), Stack = type == LogType.Log ? null : Clip(stack, 2048),
                    Frame = Thread.CurrentThread.ManagedThreadId == main ? Time.frameCount : -1
                });
            }
        }
        public void Attach() => Application.logMessageReceivedThreaded += OnLog;
        public void Detach()
        {
            Application.logMessageReceivedThreaded -= OnLog;
            lock (queue) closed = true;
        }
        public void Record(string kind, string key, object value)
        {
            Append(new JObject { ["frame"] = Time.frameCount, ["t"] = Math.Round(Seconds, 5),
                ["kind"] = kind, ["name"] = key, ["value"] = value == null ? JValue.CreateNull() : new JValue(value) });
        }
        private void Append(JObject evt)
        {
            ring[Cursor % ring.Length] = evt;
            evt["seq"] = ++Cursor;
        }
        public void Drain(int budget = 256)
        {
            while (budget-- > 0)
            {
                Entry e;
                lock (queue)
                {
                    if (queue.Count == 0) return;
                    e = queue.Dequeue();
                }
                if (e.Kind == "Warning") warnings++;
                else if (e.Kind != "Log") errors++;
                var evt = new JObject { ["kind"] = e.Kind, ["message"] = e.Text, ["frame"] = e.Frame,
                    ["t"] = Math.Round((e.Ticks - origin) / (double)Clock.Frequency, 5) };
                Append(evt);
                var key = (e.Kind, e.Text, e.Stack);
                if (!groups.TryGetValue(key, out var group))
                {
                    if (groups.Count >= 100 && (e.Kind == "Log" || groups.Count >= 160)) { ungrouped++; continue; }
                    group = (JObject)evt.DeepClone();
                    if (!string.IsNullOrEmpty(e.Stack)) group["stack"] = e.Stack;
                    group["count"] = 0;
                    groups.Add(key, group);
                }
                group["count"] = (int)group["count"] + 1;
                group["lastFrame"] = e.Frame;
                group["lastTime"] = evt["t"];
            }
        }
        // Only the game thread appends to the ring. Do not clone the journal on each frame.
        public bool ConsumeEvent(string name, ref long after)
        {
            if (after < Cursor - ring.Length)
                throw new InvalidOperationException("Event history lost before verifying " + name);
            while (after < Cursor)
            {
                var entry = ring[after++ % ring.Length];
                if ((string)entry["kind"] == "event" && (string)entry["name"] == name)
                    return true;
            }
            return false;
        }

        public JObject Events(long after, int limit)
        {
            if (after < 0 || after > Cursor || limit < 1 || limit > 4096) throw new ArgumentException("Invalid cursor or limit");
            long start = Math.Max(after, Cursor - ring.Length), end = Math.Min(Cursor, start + limit);
            var list = new JArray();
            for (long i = start; i < end; i++) list.Add(ring[i % ring.Length].DeepClone());
            return new JObject { ["events"] = list, ["cursor"] = end, ["latest"] = Cursor,
                ["lost"] = start - after, ["droppedLogs"] = Dropped };
        }
        public JObject Summary()
        {
            var info = Events(Math.Max(0, Cursor - ring.Length), ring.Length);
            info["errors"] = errors;
            info["warnings"] = warnings;
            info["ungrouped"] = ungrouped;
            info["overwritten"] = Math.Max(0, Cursor - ring.Length);
            info["logs"] = new JArray(groups.Values);
            return info;
        }
    }
}
