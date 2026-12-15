using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text.RegularExpressions;
using Newtonsoft.Json.Linq;
using UnityEditor;
using UnityEngine;
using UnityPilot.Editor.Core;

namespace UnityPilot.Editor.Handlers
{
    // One typed, read-only comparison. No script evaluation or arbitrary getters.
    internal sealed class PropertyFilter
    {
        private static readonly Regex Clause = new Regex(
            @"^\s*([\w.\[\]]+)\s*(<=|>=|==|!=|<|>)\s*(true|false|[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)\s*$",
            RegexOptions.CultureInvariant);
        private readonly string property;
        private readonly string op;
        private readonly bool? active;
        private readonly bool isBoolean;
        private readonly bool expected;
        private readonly double real;
        private readonly decimal number;
        private readonly bool decimalOk;
        private readonly List<(GameObject go, JToken value)> hits = new();
        private int examined;

        internal PropertyFilter(string clause, bool? active, string component, string since)
        {
            if (string.IsNullOrWhiteSpace(component) || !string.IsNullOrEmpty(since))
                throw Bad("A property filter requires component and cannot be used with since.");
            var match = clause.Length <= 512 ? Clause.Match(clause) : Match.Empty;
            if (!match.Success)
                throw Bad("Expected one numeric or boolean comparison, e.g. health <= 0.");
            this.active = active;
            property = match.Groups[1].Value;
            op = match.Groups[2].Value;
            var literal = match.Groups[3].Value;
            isBoolean = bool.TryParse(literal, out expected);
            if (isBoolean)
            {
                if (op != "==" && op != "!=") throw Bad("Use == or != with a boolean.");
                return;
            }
            if (!double.TryParse(literal, NumberStyles.Float, CultureInfo.InvariantCulture, out real)
                || double.IsInfinity(real) || double.IsNaN(real)
                || (real == 0 && Regex.IsMatch(literal.Split('E', 'e')[0], "[1-9]")))
                throw Bad("Expected a finite number in range.");
            // Integer comparisons must preserve IDs and counters above 2^53.
            decimalOk = decimal.TryParse(literal, NumberStyles.Float, CultureInfo.InvariantCulture, out number)
                && (number != 0 || real == 0);
        }

        private static McpToolException Bad(string message) => new McpToolException("invalid_params", message);

        internal void Consider(GameObject go, Component target)
        {
            if (active.HasValue && go.activeInHierarchy != active.Value) return;
            if (++examined > 500) throw Bad("Over 500 candidates. Narrow the name, component or object_path.");
            using var serialized = new SerializedObject(target);
            var field = SerializedPropertyPath.Find(serialized, property, out var error);
            if (field == null) throw Bad(error);
            if (field.propertyType != SerializedPropertyType.Integer &&
                field.propertyType != SerializedPropertyType.Float &&
                field.propertyType != SerializedPropertyType.Boolean)
                throw Bad("Only integer, float and boolean fields can be compared.");
            var value = SerializedValues.Read(field);
            int comparison;
            if (isBoolean && value.Type == JTokenType.Boolean)
                comparison = ((bool)value).CompareTo(expected);
            else if (!isBoolean && value.Type == JTokenType.Integer && decimalOk)
                comparison = ((decimal)value).CompareTo(number);
            else if (!isBoolean && field.propertyType == SerializedPropertyType.Float)
            {
                // Compare in the field's precision. A float 0.1f widened to double does
                // not equal the double literal 0.1. Never silently turn underflow into zero.
                bool single = field.type != "double";
                double wanted = single ? (float)real : real;
                double actual = single ? field.floatValue : field.doubleValue;
                if (double.IsNaN(actual) || double.IsInfinity(actual) || double.IsInfinity(wanted)
                    || (wanted == 0 && real != 0)) throw Bad("Comparison is outside the field's range.");
                comparison = actual.CompareTo(wanted);
            }
            else throw Bad($"The value of '{property}' is incompatible with this comparison.");
            if (op switch
            {
                "==" => comparison == 0, "!=" => comparison != 0,
                "<" => comparison < 0, "<=" => comparison <= 0,
                ">" => comparison > 0, ">=" => comparison >= 0,
                _ => false
            }) hits.Add((go, value));
        }

        internal JObject Page(int offset, int limit, string[] fields, int belowDepth)
        {
            var paths = new Tools.ObjectResolve.PathBatch();
            if (fields != null)
                for (int i = 0; i < fields.Length; i++)
                {
                    if (fields[i] == property && fields[i] != "path" && fields[i] != "instanceId")
                        fields[i] = "value";
                    if (fields[i] != "value" && fields[i] != "path" && fields[i] != "instanceId")
                        throw Bad("Property query fields are path, instanceId and value.");
                }
            var page = ListResponseBuilder.Build(hits, offset, limit, hit => new JObject
            {
                ["path"] = paths.PathOf(hit.go),
                ["instanceId"] = EntityIdCompat.WireIdOf(hit.go),
                ["value"] = hit.value
            }, fields);
            page["property"] = property;
            page["total"] = hits.Count;
            page["examined"] = examined;
            if (belowDepth != 0) page["belowMaxDepth"] = belowDepth;
            return page;
        }
    }
}
