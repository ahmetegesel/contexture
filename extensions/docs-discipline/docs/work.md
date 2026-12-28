@rhythm work
  use when: a work request arrives in a workspace with a docs corpus and no other rhythm matches
  activation: propose
  1. GATHER: the user's intent, constraints, and pointers, plus a recon subagent's facts and open questions; the docs first (ctx docs query, ctx unit load), the repo only for what the docs lacked
  2. DISCUSS: the dialogue; revealed facts, constraints, decisions, and reversals recorded as notes as they surface (ctx unit note add), and a wait opened where the work awaits someone (ctx unit wait on)
  3. DECIDE: the human's verdict is on the specification; the plan lands in the record as scopes begun (ctx unit scope begin), each with its objective, criteria, and plan lines, the specification and the execution blueprint among them
  4. GROUND: ground subagents verify the plan against the docs and the repo; per-scope corrections return (ctx unit scope update with changed or wrong)
  5. AMEND: corrections land in place through each kind's own update with changed or wrong and its why; material changes return to the human
  6. EXECUTE: one subagent per scope (small same-shape scopes batch), each delegated as a lane (ctx unit lane delegate); parallel on independence; plan lines tick as steps finish (ctx unit plan tick); the doc change lands with its code change through the ctx docs write verbs (docs-are-code)
  7. GUARDS: the mechanical checks green before any review (ctx docs audit over the corpus, ctx docs check over the delta, ctx unit check over the unit's records; the framing leak check: the loader names only the generic sections and the core restates no module's framing; the change's own checks)
  8. REVIEW+HARDEN+VERIFY: one fresh subagent; independent review, findings settled (ctx unit finding settle) and hardened, the docs gate re-proven (ctx docs audit, ctx docs check, ctx docs gate)
  9. LAND: one act after the gates green, the human's sign-off first (the shape lives in @git when the git package is installed)
  10. SETTLE: notes no longer in front are let go (ctx unit note let-go), what the work taught is settled or replaced (ctx unit finding settle, ctx unit finding replace), and ctx docs gate and ctx unit check <unit> read clean
  ground: the rules live in the docs laws and, when the workspace keeps one, its own conventions (ctx docs query workspace --rules); the grammar is enforced by the ctx docs write verbs
