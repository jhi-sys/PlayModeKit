using NUnit.Framework;
using System.Collections;
using UnityEngine.TestTools;
public class PilotPlayTest {
    [UnityTest] public IEnumerator Advances() {
        int f = UnityEngine.Time.frameCount;
        yield return null;
        Assert.Greater(UnityEngine.Time.frameCount, f);
    }
}
