using UnityEngine;
public class PilotTarget : MonoBehaviour
{
    public int count;
    public long bag=9007199254740993L;
    public string longText = new string('a',512)+"tail";
#pragma warning disable UAC0009 // Mirrors the test package assembly constraint.
#if UNITY_EDITOR || DEVELOPMENT_BUILD
    public int tick;
    void Update() { tick++; }
    void OnEnable() { UnityPilot.Observer.Input += OnInput; }
    void OnDisable() { UnityPilot.Observer.Input -= OnInput; }
    void OnInput(string action)
    {
        if (action == "advance")
        {
            transform.position += Vector3.right * 2;
            count++;
            UnityPilot.Observer.Mark("moved");
            for (int i = 0; i < 3; ++i) Debug.Log("pilot fixture");
        }
        else if (action == "twice")
        {
            UnityPilot.Observer.Mark("moved", "first");
            UnityPilot.Observer.Mark("moved", "second");
        }
        else if (action == "late")
        {
            System.Threading.Thread.Sleep(75);
            UnityPilot.Observer.Mark("moved");
        }
        else if (action == "overflow")
        {
            for (int i = 0; i < 40; i++) UnityPilot.Observer.Mark("moved");
        }
        else if (action == "error") Debug.LogError("pilot intentional failure");
        else if (action == "thread") System.Threading.Tasks.Task.Run(() => Debug.LogError("pilot worker failure"));
    }
#endif
}
