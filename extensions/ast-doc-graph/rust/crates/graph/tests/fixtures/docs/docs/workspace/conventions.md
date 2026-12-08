@doc conventions conventions
  repo: workspace
  description: "The workspace's normative rules for the demo corpus"
  sources: [AGENTS.md, .contexture/laws/core.md]

@rule style/naming
  directive: must
  statement: "Public symbols carry a docstring"
  status: followed
  prevalence: universal
  layer: workspace
  provenance: extracted
  evidence: "orderFlow, OrderService.save (orderFlow, save)"
  caution: "A missing docstring hides the rule"

@rule style/naming
  directive: should
  statement: "Public symbols carry a docstring"
  status: aspirational
  prevalence: dominant
  layer: repo
  provenance: ratified
  evidence: "orderFlow"
  detail: "A second rule with the same statement takes a numbered slug"

@rule errors/never-swallow
  directive: never
  statement: "A read failure is named, never swallowed: the caller sees it"
  status: followed
  prevalence: universal
  layer: workspace
  provenance: extracted
  evidence: "readConfig; `loadSettings()`"
  anti: "catch (error) {}"
  good: "return Err(error)"
