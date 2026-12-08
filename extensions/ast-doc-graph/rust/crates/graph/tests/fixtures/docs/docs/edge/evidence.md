@doc structural evidence
  repo: demo
  description: "The evidence heuristics in one page"
  sources: [src/evidence/**]

@contract
  - rule: "A parenthetical group of identifiers is a symbol list"
    evidence: "src/evidence/a.ts (alpha, beta, gamma)"
  - rule: "A mixed parenthetical group contributes no symbol"
    evidence: "src/evidence/b.ts (delta, two words)"
  - rule: "A tail after in or at names the file, never the symbol"
    evidence: "epsilon in src/evidence/c.ts"
  - rule: "A path with an anchor keeps the symbol after the hash"
    evidence: "src/evidence/d.ts#zeta"
  - rule: "Quoted and backticked names lose their marks"
    evidence: "`eta`, 'theta', \"iota\""
  - rule: "A call form and a bang lose their suffix"
    evidence: "kappa()! lambda"
  - rule: "An excluded keyword is never a symbol"
    evidence: "export, const, function, return, mu"
  - rule: "A qname keeps its dotted form"
    evidence: "OrderService.save, cart.items.reduce"
