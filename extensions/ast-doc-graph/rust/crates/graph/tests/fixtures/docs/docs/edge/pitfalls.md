@doc structural edge
  repo: workspace
  description: "Pitfall id and severity edge shapes"
  sources: [src/edge/**]

@pitfalls
  - id: edge-p3
    summary: "A numbered pitfall id"
  - id: pitfall:edge-p-abc12
    summary: "An addressable pitfall id"
    class: tech-debt
    severity: critical
  - id: custom-p1
    summary: "An id without the doc slug"
  - id: edge:edge-p9
    summary: "An id with the doc slug and a colon"
  ! [low/gotcha] bang-p2: A bang pitfall inside the block
    trigger: "A trigger at indent four"
    evidence: "bangSym"
    consequence: "The pitfall lands with its detail"
