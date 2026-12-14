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
