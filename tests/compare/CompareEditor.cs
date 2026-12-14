using System;
using System.IO;
using UnityEditor;
public static class CompareEditor {
    public static void Start() {
        if (!UnityEngine.Application.isBatchMode || !File.Exists("benchmark.test"))
            throw new InvalidOperationException("Dedicated fixture only");
        var stopAt = DateTime.UtcNow.AddMinutes(15);
        EditorApplication.update += () => {
            if (DateTime.UtcNow > stopAt || File.Exists("finish.test")) EditorApplication.Exit(0);
        };
        // The upstream package does not auto-start its listener in batch mode.
        var host = Type.GetType("UnityMCP.Editor.Core.McpHttpServer, UnityMCP.Editor", true);
        var services = Type.GetType("UnityMCP.Editor.Core.McpServiceManager, UnityMCP.Editor", true);
        var service = Activator.CreateInstance(host);
        var registry = services.GetProperty("Instance").GetValue(null);
        services.GetMethod("RegisterService").MakeGenericMethod(host).Invoke(registry, new[]{service});
        EditorApplication.quitting += () => ((IDisposable)service).Dispose();
        host.GetMethod("Start").Invoke(service, new object[]{null});
        File.WriteAllText("ready.test", System.Diagnostics.Process.GetCurrentProcess().Id.ToString());
    }
}
