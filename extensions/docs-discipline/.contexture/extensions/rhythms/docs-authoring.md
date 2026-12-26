@rhythm docs-authoring
  use when: a workspace, repository, or unit has no docs yet, or a doc set needs writing from scratch
  activation: propose
  1. SYNC: checkout current with remote; clean working tree
  2. MAP: recon subagent maps scopes; workspace scope seeds the workspace system map (workspace/system-map, @components) as the accumulating roadmap; component scope inventories code packages, datastores (tables/topics/buckets), auxiliary tools (utils/scripts), and cross-boundary exports; slices target into coherent scopes by domain and intent with scoped sources globs, never a folder by folder mirror (one doc per folder hides the units readers need); output lands in the MAP lane's report (ctx unit get unit#<unit>/lane/<lane>/report)
  3. PLAN: the MAP lane report drives the declaration of work: one scope begun per mapped unit or component (ctx unit scope begin), referencing the lane report, with its objective, criteria, and plan lines; drafting never begins without its scopes declared
  4. DRAFT: one subagent per scope, or per repo when scopes share context, parallel on independence; each scope delegated as a lane (ctx unit lane delegate) and turned in hand (ctx unit scope turn-to), plan lines ticked as steps finish (ctx unit plan tick); drafted per the docs module's grammar (the write verbs enforce it) and written through ctx docs write (a whole first extraction) or ctx docs new and the block verbs, establishing structural baseline (layers, stages, deployables, core responsibilities)
  5. INTERROGATE: adversarial deep-dive of the drafted units against the code per the grammar's method comments; drafts updated with grounded evidence, no unverified claims
  6. AUDIT: ctx docs audit over the drafts; zero errors
  7. COVERAGE: ctx docs check over the repository's tracked files; uncovered paths widen a scope's sources or begin a new scope for the gap (ctx unit scope begin) with its plan line
  8. RECONCILE: semantic depth and boundary audit in subagents; thin docs return to INTERROGATE; merges, splits, and cross-unit edges settle through each kind's own update with changed or wrong (ctx unit scope update, ctx unit finding settle); audit and coverage re-verified
  9. PROJECT: ctx docs query for the new units and their file owners; the projection reads clean; no draft counts as landed before the audit, the check, and the query read clean
  10. TRACE+ACCUMULATE: a cross-repository boundary trace subagent verifies the system map's claims against code, traces new boundaries, and links connected unit docs with reciprocal @see_also pointers
  11. REFRESH: run @refresh
  ground: the procedure lives in these steps; the shape lives in the docs module's grammar, which the ctx docs write verbs enforce; the output rules in the docs laws (@laws#greppable-evidence, @laws#fixed-pitfalls, @laws#section-refs)
