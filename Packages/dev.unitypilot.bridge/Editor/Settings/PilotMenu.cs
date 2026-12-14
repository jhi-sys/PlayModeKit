using System;
using System.Diagnostics;
using System.IO;
using System.Text;
using System.Threading.Tasks;
using Newtonsoft.Json.Linq;
using UnityEditor;
using UnityPilot.Editor.Core;

namespace UnityPilot.Editor.Settings
{
    internal static class PilotMenu
    {
        const string Root = "Tools/PlayModeKit/";
        static McpHttpServer Service => McpServiceManager.Instance.GetService<McpHttpServer>();

        static string Home => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "PlayModeKit");
        static string Project => Directory.GetParent(UnityEngine.Application.dataPath).FullName;
        static bool testing;

        [MenuItem(Root + "Check connection")]
        static async void Check()
        {
            if (testing) return;
            testing = true;
            try
            {
                string path = Path.Combine(Home, "playmodekit.exe");
                if (!File.Exists(path)) throw new Exception("Install the user CLI with PlayModeKit-Setup.exe. Portable users can run health --check in their shell.");
                int pid = Process.GetCurrentProcess().Id;
                string root = Project;
                // Leave Unity's main thread free to handle the CLI's play_mode_status request.
                var answer = await Task.Run(() => Probe(path, root));
                var result = answer["result"];
                if ((bool?)result?["verified"] != true || (int?)result?["pid"] != pid)
                    throw new Exception((string)answer["error"]?["message"] ?? "Unexpected Editor or response. Retry when compilation finishes.");
                EditorUtility.DisplayDialog("PlayModeKit", $"Connected · {root}\n{result["edition"]} v{result["bridgeVersion"]} · {result["roundTripMs"]} ms\nCodex skill · {result["local"]?["skill"]}", "OK");
            }
            catch (Exception e) { EditorUtility.DisplayDialog("PlayModeKit", e.Message, "OK"); }
            finally { testing = false; }
        }

        internal static JObject Probe(string executable, string project)
        {
            using var p = Process.Start(new ProcessStartInfo(executable,
                $"--project \"{project}\" --timeout 8 health --check") {
                UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true,
                StandardOutputEncoding = Encoding.UTF8
            });
            var output = p.StandardOutput.ReadToEndAsync();
            if (!p.WaitForExit(12000))
            {
                p.Kill();
                throw new TimeoutException("No response. Wait for Unity to finish loading and retry.");
            }
            return JObject.Parse(output.GetAwaiter().GetResult());
        }

        [MenuItem(Root + "Open manager")]
        static void Manage()
        {
            var path = Path.Combine(Home, "playmodekit-manager.exe");
            if (!File.Exists(path)) { EditorUtility.DisplayDialog("PlayModeKit", "Run PlayModeKit-Setup.exe first.", "OK"); return; }
            Process.Start(new ProcessStartInfo(path, $"--project \"{Project}\"") { UseShellExecute = true });
        }

        [MenuItem(Root + "Restart local bridge")]
        static void Restart()
        {
            if (Service.IsRunning) Service.Stop();
            Service.Start();
        }

        [MenuItem(Root + "Start local bridge")]
        static void Start() => Service.Start();
        [MenuItem(Root + "Start local bridge", true)]
        static bool CanStart() => McpServiceManager.Instance.TryGetService<McpHttpServer>(out var server) && !server.IsRunning;

        [MenuItem(Root + "Stop local bridge")]
        static void Stop() => Service.Stop();
        [MenuItem(Root + "Stop local bridge", true)]
        static bool CanStop() => McpServiceManager.Instance.TryGetService<McpHttpServer>(out var server) && server.IsRunning;

        [MenuItem(Root + "Start on launch (all projects)")]
        static void Toggle()
        {
            var settings = McpSettings.instance;
            settings.autoStartOnLaunch = !settings.autoStartOnLaunch;
            settings.Save();
        }
        [MenuItem(Root + "Start on launch (all projects)", true)]
        static bool Validate()
        {
            Menu.SetChecked(Root + "Start on launch (all projects)", McpSettings.instance.autoStartOnLaunch);
            return true;
        }
    }
}
