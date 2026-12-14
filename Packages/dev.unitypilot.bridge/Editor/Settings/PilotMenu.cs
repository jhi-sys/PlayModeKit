using UnityEditor;
using UnityPilot.Editor.Core;

namespace UnityPilot.Editor.Settings
{
    internal static class PilotMenu
    {
        const string Root = "Tools/UnityPilot/";
        static McpHttpServer Service => McpServiceManager.Instance.GetService<McpHttpServer>();

        [MenuItem(Root + "Start local bridge")]
        static void Start() => Service.Start();
        [MenuItem(Root + "Start local bridge", true)]
        static bool CanStart() => McpServiceManager.Instance.TryGetService<McpHttpServer>(out var server) && !server.IsRunning;

        [MenuItem(Root + "Stop local bridge")]
        static void Stop() => Service.Stop();
        [MenuItem(Root + "Stop local bridge", true)]
        static bool CanStop() => McpServiceManager.Instance.TryGetService<McpHttpServer>(out var server) && server.IsRunning;

        [MenuItem(Root + "Start on launch")]
        static void Toggle()
        {
            var settings = McpSettings.instance;
            settings.autoStartOnLaunch = !settings.autoStartOnLaunch;
            settings.Save();
        }
        [MenuItem(Root + "Start on launch", true)]
        static bool Validate()
        {
            Menu.SetChecked(Root + "Start on launch", McpSettings.instance.autoStartOnLaunch);
            return true;
        }
    }
}
