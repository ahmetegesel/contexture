@doc structural shapes extra
  repo: workspace
  description: "Header, block, and drop shapes"
  sources: [
    src/shapes/a.ts,
    src/shapes/b.ts]

@contract
  - rule: "A rule with no evidence keeps an empty symbol list"
  - rule: "A rule with an absence scope ignores it"
    absence_scope: [src/generated/**]
    evidence: "scopedRule"
  - rule:
  - rule: "A statement with a colon ends its slug there: the rest is prose"
    evidence: "colonRule"
  - rule: "A dependency rule is a contract rule too"
    evidence: "dependencyRule"

@dependency_rules
  - rule: "The dependency block reads as contract rules"
    evidence: "depRule"
    detail ::
      The dependency detail scalar.

@stages
  - stage: "A stage with evidence"
    order: 1
    description: "A stage never becomes a rule"
    evidence: "stageSymbol"

@contract
  - rule: "The next contract rule follows the stage block"
    evidence: "afterStage"

@pitfalls
  - id: shapes-p1
    summary: "A pitfall before the renamed field"
    class: gotcha
    severity: low
    consequence: "The first consequence"
  - id: shapes
    statement: "A statement field names the pitfall"
    type: bug
    trigger: "A trigger"
    evidence: "shapesSym"
    detail: "A flat detail"
  - id: shapes-p2
    summary:
  - id: shapes-p3
    summary: "A pitfall with a repeated evidence set"
    evidence: "shapesSym; shapesSym"
