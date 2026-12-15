using System.Collections.Generic;
using UnityEngine;

public static class GridCheck
{
    public static bool Correct()
    {
        var expected = new HashSet<Vector3>();
        for (int i = 0; i < 100; i++)
            expected.Add(new Vector3(i % 10 * 2, 0, i / 10 * 2));
        var scene = UnityEngine.SceneManagement.SceneManager.GetActiveScene();
        var roots = scene.GetRootGameObjects();
        var positions = new HashSet<Vector3>();
        var names = new HashSet<string>();
        bool valid = roots.Length == expected.Count;
        foreach (var obj in roots)
        {
            positions.Add(obj.transform.position);
            var mesh = obj.GetComponent<MeshFilter>();
            valid &= names.Add(obj.name) && mesh && mesh.sharedMesh &&
                     mesh.sharedMesh.name == "Cube" && obj.GetComponent<BoxCollider>();
        }
        return valid && positions.SetEquals(expected);
    }
}
