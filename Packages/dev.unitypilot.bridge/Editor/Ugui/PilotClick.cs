using UnityEditor;
namespace UnityPilot.Editor.Ugui
{
    [InitializeOnLoad]
    internal static class PilotClick
    {
        static PilotClick()
        {
            Observer.ClickHandler = path => UiClickTools.Click(objectPath: path, waitFrames: 0, textChanges: false);
        }
    }
}
