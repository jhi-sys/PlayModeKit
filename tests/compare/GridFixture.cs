using System;
using System.IO;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

// This fixture owns a temporary scene in a disposable batch Editor.
public static class GridFixture
{
    public static void Start()
    {
        if (!Application.isBatchMode || !File.Exists("benchmark.test"))
            throw new InvalidOperationException("Dedicated fixture only");

        EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        EditorApplication.update += Validate;
        CompareEditor.Start();
    }

    static void Validate()
    {
        if (!File.Exists("validate.test")) return;
        File.Delete("validate.test");
        bool valid = GridCheck.Correct();
        EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        File.WriteAllText("checked.tmp", valid ? "pass" : "invalid grid");
        File.Move("checked.tmp", "checked.test");
    }
}
