# Origin and modifications

This distribution contains a modified fork of [UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/tree/7647bcab0ef8af53aff4c8f76cda502343d501ce), copyright (c) 2025 いすず. Its MIT license is included at the root and in the Unity package. The upstream reference pages in docs/upstream retain their original scope.

RAVE (originally UnityPilot) contains an independent Rust CLI and asset graph, a Codex skill, a modified C# Editor bridge and a new C# runtime observer. The fork uses separate assembly names, asset identifiers, settings and instance storage. It keeps the upstream REST and MCP endpoints, tool handlers, main thread dispatcher and job handling. Changes include a separate Roslyn overlay, a compact Editor menu, TypeCache discovery, component caching, scene batches, session tracking, test-run restoration and gameplay verification. The default package omits the optional Roslyn compiler and script tool. The Extended variant includes its own Third Party Notices.md with the .NET and Roslyn notices.

The MIT license applies to the project source except for the separately licensed dependencies. See THIRD_PARTY.md for the Rust dependency licenses. RAVE (formerly PlayModeKit and UnityPilot) is independent of the UnityMCP authors. Its original package identifier, assembly names and state directory remain for compatibility.

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
