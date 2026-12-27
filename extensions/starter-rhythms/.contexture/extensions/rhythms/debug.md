@rhythm debug
  use when: a failure needs root-cause: a bug, a flaky test, an unexpected behavior
  activation: propose
  1. REPRODUCE: a red reproduction exists and is recorded in a note with its ref (ctx unit note add --ref=...); the error read whole; the record consulted first (ctx unit load)
  2. TRACE: root-cause trace to the original trigger; recent changes checked; boundaries instrumented
  3. HYPOTHESIS: one minimal hypothesis at a time, its prediction stated; three failed fixes stop the loop and question the architecture with the human
  4. FIX: one fix at the root, never the symptom; defense-in-depth where the layer warrants; the fix lands with its note and the finding it settles (ctx unit finding settle)
  5. VERIFY: the reproduction passes; regressions checked; evidence fresh; the mechanical checks where the change carries them (ctx unit check, and ctx docs audit and ctx docs check where the workspace keeps a corpus)
  6. SETTLE: the finding the fix taught is settled or replaced (ctx unit finding settle, ctx unit finding replace), notes no longer in front are let go (ctx unit note let-go), and ctx unit check <unit> reads clean
