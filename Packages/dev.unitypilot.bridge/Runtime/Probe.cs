using System;
using System.Linq;
using System.Reflection;
using UnityEngine;
using UnityEngine.SceneManagement;

namespace UnityPilot
{
    // Resolve once. A destroyed Unity object forces a fresh resolution after scene changes.
    internal sealed class Probe
    {
        private readonly string path;
        private readonly string component;
        private readonly string[] segments;
        private UnityEngine.Object target;
        private MemberInfo[] members;
        public object Last;
        public bool Ready;
        public string Issue;

        public Probe(string selector)
        {
            var parts = selector?.Split(':');
            if (parts == null || parts.Length != 3 || !parts[0].StartsWith("/") ||
                parts.Any(string.IsNullOrWhiteSpace)) throw new ArgumentException("Use /Root/Object:Component:field.subfield");
            path = parts[0];
            component = parts[1];
            segments = parts[2].Split('.');
        }

        private void Resolve()
        {
            var names = path.Substring(1).Split('/');
            Transform found = null;
            for (int i = 0; i < SceneManager.sceneCount; i++)
            {
                var scene = SceneManager.GetSceneAt(i);
                if (!scene.isLoaded) continue;
                foreach (var root in scene.GetRootGameObjects())
                {
                    if (root.name != names[0]) continue;
                    Transform t = root.transform;
                    for (int j = 1; j < names.Length && t; j++)
                    {
                        Transform child = null;
                        foreach (Transform x in t)
                        {
                            if (x.name != names[j]) continue;
                            if (child) throw new InvalidOperationException($"Ambiguous path {path}");
                            child = x;
                        }
                        t = child;
                    }
                    if (!t) continue;
                    if (found) throw new InvalidOperationException($"Ambiguous path {path}");
                    found = t;
                }
            }
            if (!found) { Issue = "Missing " + path; return; }
            UnityEngine.Object obj = found.gameObject;
            if (component != "GameObject")
            {
                obj = found.GetComponents<Component>().Where(x => x && (x.GetType().Name == component ||
                    x.GetType().FullName == component)).SingleOrDefault();
                if (!obj) { Issue = "Missing " + component + " on " + path; return; }
            }
            var type = obj.GetType();
            const BindingFlags flags = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
            members = new MemberInfo[segments.Length];
            for (int i = 0; i < members.Length; i++)
            {
                var member = segments[i];
                var field = type.GetField(member, flags);
                if (field != null) { members[i] = field; type = field.FieldType; continue; }
                var prop = type.GetProperty(member, BindingFlags.Instance | BindingFlags.Public);
                if (prop == null || prop.GetGetMethod() == null || prop.GetIndexParameters().Length > 0 ||
                    member == "material" || member == "materials" || member == "mesh")
                    throw new InvalidOperationException($"Missing or unsafe getter {type.Name}.{member}");
                members[i] = prop;
                type = prop.PropertyType;
            }
            if (!(type.IsPrimitive || type == typeof(string) || type.IsEnum))
                throw new InvalidOperationException("Watch scalar leaves, e.g. position.y");
            target = obj;
        }

        public bool Sample()
        {
            if (!target) Resolve();
            if (!target) { Ready = false; return false; }
            object v = target;
            foreach (var m in members)
            {
                if (v == null) { Issue = "Null intermediate in " + path; Ready = false; return false; }
                v = m is FieldInfo field ? field.GetValue(v) : ((PropertyInfo)m).GetValue(v);
            }
            if (v is Enum) v = v.ToString();
            if (v is string s && s.Length > 512) v = s.Substring(0, 512);
            if ((v is float f && !float.IsFinite(f)) || (v is double d && !double.IsFinite(d)))
                throw new InvalidOperationException("Non-finite value at " + path);
            var changed = !Ready || !Equals(v, Last);
            Ready = true;
            Issue = null;
            Last = v;
            return changed;
        }
    }
}
