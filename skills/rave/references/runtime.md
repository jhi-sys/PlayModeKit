# Runtime plans

Example for a project with a /Player object and a PlayerController.health field

```json
{
  "seconds": 4,
  "watch": {"hp":"/Player:PlayerController:health","height":"/Player:Transform:position.y"},
  "always": [{"expect":"hp","op":">=","value":0}],
  "steps": [{"expect":"height","op":">","value":-10,"within":1}],
  "failOn":"error",
  "history":512
}
```

- `& $u --timeout 60 --out report.json run plan.json --capture-on-fail Temp/fail.png` owns Play Mode and normally leaves it on completion. `--keep` preserves it for inspection. Use `pauseOnFail: true` with `--keep` to freeze on failure.
- For long runs choose `--strict-evidence --stream-out NEW.ndjson`. This requires a new path. Inspect `evidence.streamComplete` and `streamLost` in the final report. If delivery was complete, use the file for the event history and `journal.recentEvents` for brief failure context.
- `& $u watch plan.json --stream` attaches to an already playing, unpaused Editor. Read NDJSON events and the final JSON. `watch --seconds 10` checks logs alone. A separate CLI can use `events --after 0`, `report`, or `cancel`.
- `& $u player Game.exe plan.json --headless` launches a RAVE Development Build (add --stream for event deltas), waits for its report and enforces a timeout on that child. Omit --headless for graphics. A windowed game or an OS input test may require attention.
- For paused stepping use `play --paused`, `step --count 60 --changes --paths '@scene:/Player/Transform/position'`, and `stop` in a finally block only if you started play. The path syntax differs from scenario probes.

Seconds are wall time after the first sample. Set warmupFrames to 2 for slow Editor startup. Logs still start before scene load. Sampling runs in LateUpdate, every frame unless sampleHz is set. Each named watch uses an absolute scene path, a component name (or GameObject), and a scalar path separated by colons. Use side-effect-free getters. Always checks run at each sample. At most one step completes per frame. Events and waits can progress between samples. Event deadlines use arrival time. State checks still require a sample before the deadline. Use integer history and warmupFrames. String comparisons use the original value. Reports show up to 512 UTF-16 units with the original length in valueLengths. Use compatible scalar types for comparisons.

Steps support `{"wait":0.3}`, `{"click":"/Canvas/Go"}` (Editor uGUI), `{"send":"Jump"}` (requires a project handler for UnityPilot.Observer.Input), `{"event":"Landed"}` (requires Observer.Mark), `{"record":"height","as":"start"}`, and `{"expect":"height","op":">","value":{"from":"start","add":0.5},"within":1}`. A send invokes project code and does not prove input hardware binding. For performance gates use minFps or maxP95Ms. For GPU/CPU diagnostics check `tools render_profile_frame`.

Events are consumed in order. A send or click resets the cursor just before dispatch, including synchronous callbacks. Repeated events are distinct. If the journal overwrites required evidence the check fails. Increase history up to 4096 if necessary. An observation without assertions cannot establish gameplay correctness. Look for failedStep (zero-based), reason, nextStep and journal in the final report. A screenshot may be later than the failure. Preserve the final JSON with --out before a domain reload.
