using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

// This fixture owns a temporary scene in a disposable batch Editor.
public static class GridFixture
{
    static readonly HashSet<Vector3> Expected = new HashSet<Vector3>();

    public static void Start()
    {
        if (!Application.isBatchMode || !File.Exists("benchmark.test"))
            throw new InvalidOperationException("Dedicated fixture only");

        for (int i = 0; i < 100; i++)
            Expected.Add(new Vector3(i % 10 * 2, 0, i / 10 * 2));

        EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        EditorApplication.update += Validate;
        CompareEditor.Start();
    }

    static void Validate()
    {
        if (!File.Exists("validate.test")) return;
        File.Delete("validate.test");
        var scene = UnityEngine.SceneManagement.SceneManager.GetActiveScene();
        var roots = scene.GetRootGameObjects();
        var positions = new HashSet<Vector3>();
        var names = new HashSet<string>();
        bool valid = roots.Length == Expected.Count;
        foreach (var obj in roots)
        {
            positions.Add(obj.transform.position);
            var mesh = obj.GetComponent<MeshFilter>();
            valid &= names.Add(obj.name) && mesh && mesh.sharedMesh &&
                     mesh.sharedMesh.name == "Cube" && obj.GetComponent<BoxCollider>();
        }
        valid &= positions.SetEquals(Expected);
        EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        File.WriteAllText("checked.tmp", valid ? "pass" : "invalid grid");
        File.Move("checked.tmp", "checked.test");
    }
}
