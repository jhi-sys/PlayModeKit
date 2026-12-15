using Newtonsoft.Json.Linq;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityPilot.Editor.Core.Attributes;
public static class PilotFixtureTools
{
    [McpTool("fixture_setup", "Creates the isolated UnityPilot test scene")]
    public static JObject Setup()
    {
        var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        new GameObject("PilotTarget").AddComponent<PilotTarget>();
        var camera = new GameObject("Camera").AddComponent<Camera>();
        camera.tag = "MainCamera";
        camera.transform.position = new Vector3(0,0,-5);
        GameObject.CreatePrimitive(PrimitiveType.Cube);
        new GameObject("EventSystem",typeof(UnityEngine.EventSystems.EventSystem));
        var canvas = new GameObject("Canvas",typeof(Canvas),typeof(UnityEngine.UI.GraphicRaycaster));
        canvas.GetComponent<Canvas>().renderMode = RenderMode.ScreenSpaceOverlay;
        var button = new GameObject("Go",typeof(RectTransform),typeof(UnityEngine.UI.Image),typeof(UnityEngine.UI.Button),typeof(PilotButton));
        button.transform.SetParent(canvas.transform,false);
        bool saved = EditorSceneManager.SaveScene(scene, "Assets/Pilot.unity");
        EditorBuildSettings.scenes = new[]{new EditorBuildSettingsScene("Assets/Pilot.unity",true)};
        return new JObject { ["saved"]=saved };
    }
    [McpTool("fixture_duplicates", "Add repeated names and an inactive parent to the disposable scene")]
    public static JObject Duplicates()
    {
        var root = new GameObject("Group");
        for (int i = 0; i < 3; i++)
        {
            var child = new GameObject(i == 2 ? "Esc/Node" : "Twin");
            child.transform.SetParent(root.transform, false);
            child.transform.localPosition = new Vector3(i + 3, 0.1f, 0);
        }
        root.SetActive(false);
        return new JObject { ["created"] = true };
    }
    [McpTool("fixture_history", "Inspect or step the isolated Editor undo history")]
    public static JObject History([McpArg("action", "undo, redo or inspect")] string action = "inspect")
    {
        if (action == "undo") Undo.PerformUndo();
        else if (action == "redo") Undo.PerformRedo();
        else if (action != "inspect") throw new System.ArgumentException(nameof(action));

        var last = GameObject.Find("Bulk99");
        var small = GameObject.Find("Bulk2");
        return new JObject
        {
            ["noCollider"] = small && !small.GetComponent<Collider>(),
            ["selected"] = Selection.activeGameObject ? Selection.activeGameObject.name : null,
            ["prior"] = GameObject.Find("Prior") != null,
            ["placed"] = last && last.transform.localPosition == new Vector3(18, 0, 18),
            ["cube"] = last && last.GetComponent<BoxCollider>() && last.GetComponent<MeshFilter>(),
        };
    }
    [McpTool("fixture_error", "Log an intentional test error")]
    public static JObject Error()
    {
        Debug.LogError("pilot intentional baseline");
        return new JObject();
    }
    [McpTool("fixture_quit", "Quit the isolated test Editor")]
    public static JObject Exit()
    {
        EditorApplication.delayCall += () => EditorApplication.Exit(0);
        return new JObject();
    }
}
