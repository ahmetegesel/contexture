@contract
  - rule: "A rule before any doc line"
    evidence: "earlyRule"

! [high/bug] leftover-p1: A bang pitfall before any doc line

@doc overview leftover
  repo: demo
  description: "A page whose first blocks carry no doc"
  sources: [src/prose/**]

@contract
  - rule: "The doc's own rule is kept"
    evidence: "keptRule"
