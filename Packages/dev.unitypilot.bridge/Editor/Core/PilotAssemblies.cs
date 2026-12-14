using System;
using System.Reflection;
using System.Linq;
namespace UnityPilot.Editor.Core
{
    internal static class PilotAssemblies
    {
        public static Assembly[] Loaded()
        {
#if UNITY_6000_6_OR_NEWER
            return UnityEngine.Assemblies.CurrentAssemblies.GetLoadedAssemblies().ToArray();
#else
            return AppDomain.CurrentDomain.GetAssemblies();
#endif
        }
    }
}
