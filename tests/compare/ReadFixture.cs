using System;
using System.IO;
using UnityEngine;

public static class ReadFixture
{
    public static void Start()
    {
        if (!Application.isBatchMode || !File.Exists("benchmark.test"))
            throw new InvalidOperationException("Dedicated fixture only");

        for (int i = 0; i < 64; i++)
            new GameObject("Probe" + i).transform.localPosition = new Vector3(i + 1, 0, 0);

        CompareEditor.Start();
    }
}
