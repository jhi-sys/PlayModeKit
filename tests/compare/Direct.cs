using System;
using System.Diagnostics;
using System.IO;
using UnityEngine;
using UnityEditor.SceneManagement;
using UnityEngine.SceneManagement;

// Standalone Editor script. The project contains no RAVE or MCP packages.
public static class Direct
{
    [Serializable]
    public class Result
    {
        public double bodyMs;
        public float[] values;
        public bool grid;
    }

    public static void Run()
    {
        if (!Application.isBatchMode || !File.Exists("benchmark.test") || File.Exists("direct.json"))
            throw new InvalidOperationException("Dedicated fixture only");
        bool grid = File.Exists("grid.test");
        EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        if (!grid)
            for (int i = 0; i < 64; i++)
                new GameObject("Probe" + i).transform.localPosition = new Vector3(i + 1, 0, 0);

        var data = new Result();
        var timer = Stopwatch.StartNew();
        if (grid)
        {
            for (int i = 0; i < 100; i++)
            {
                var cube = GameObject.CreatePrimitive(PrimitiveType.Cube);
                cube.name = "Tile" + i;
                cube.transform.position = new Vector3(i % 10 * 2, 0, i / 10 * 2);
            }
        }
        else
        {
            data.values = new float[64];
            var roots = SceneManager.GetActiveScene().GetRootGameObjects();
            foreach (var go in roots)
                if (go.name.StartsWith("Probe", StringComparison.Ordinal))
                    data.values[int.Parse(go.name.Substring(5))] = go.transform.localPosition.x;
        }

        timer.Stop();
        data.bodyMs = timer.Elapsed.TotalMilliseconds;
        if (grid) data.grid = GridCheck.Correct();
        File.WriteAllText("direct.json", JsonUtility.ToJson(data));
    }
}
