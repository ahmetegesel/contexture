@doc architecture guide
  repo: demo
  description: "A flat guide page"
  keywords: [guide]

@rule security/never-log
  statement: "A token never reaches a log line"
  evidence: "redactToken, src/auth/log.ts (redactToken)"
  anti: "log(token)"
  good: "log(redactToken(token))"
