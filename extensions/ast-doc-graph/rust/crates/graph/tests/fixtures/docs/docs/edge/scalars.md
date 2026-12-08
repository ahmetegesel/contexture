@doc cross-cutting scalars
  repo: workspace
  description ::
    A multiline description.

    It keeps a blank line inside and trims the edges.
  sources: [src/a.ts,
    src/b.ts,
    src/c.ts]
  keywords: [one,
    two]

@contract
  - rule: "A scalar detail keeps its lines"
    evidence: "scalarSym"
    detail ::
      First line.
      Second line.
  - rule: "A scalar caution keeps its text"
    evidence: "scalarSym"
    detail: "A flat detail"

@rule scalars/flow
  statement: "A rule detail scalar keeps its lines"
  evidence: "ruleSym"
  detail ::
    The block scalar body.
    The second line.

@pitfalls
  - id: scalars-p1
    summary: "A pitfall consequence scalar"
    class: drift-risk
    severity: low
    consequence ::
      The consequence line one.
      The consequence line two.
    evidence: "pitfallSym"
