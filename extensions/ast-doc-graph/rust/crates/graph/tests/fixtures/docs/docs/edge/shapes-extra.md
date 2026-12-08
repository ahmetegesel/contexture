@doc structural shapes-extra docs extra tokens ignored
  repo: demo
  summary: "A summary alias names the description"
  sources: [src/shapes/**]
  keywords: [shapes]

@rule alpha/no-statement
  evidence: "noStatement"

@rule alpha/second-slug
  statement: "The slug comes from the header, not the statement"
  evidence: "secondSlug"
  caution: "A caution is a flat detail"

@rule alpha/no-statement
  statement: "A repeated header slug takes the next number"
  evidence: "againSlug"

@responsibilities
  - "A responsibility item never becomes a rule"
    id: shapes-o-abc12

@contract
  - rule: "A contract rule after the rule blocks"
    evidence: "contractAfterRules"
    detail: "A flat contract detail"
