using UnityEngine;
namespace UnityPilot
{
    [DefaultExecutionOrder(32000)]
    public sealed class PilotDriver : MonoBehaviour
    {
        private void LateUpdate() => Observer.Tick();
        private void OnDestroy() => Observer.Shutdown();
    }
}
