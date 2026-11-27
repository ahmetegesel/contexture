@anchor A1 ("continues A0", attention: fresh unit; objective: the planted record an old consolidation fold left; git: main...origin/main)

@entry 2026-09-27-fr-01
  ANCHOR: A1
  WHAT: "Kickoff: the work begins"
  THREAD: none

@entry 2026-09-27-fr-02
  ANCHOR: A1
  WHAT: "Open thread: waiting on the human"
  THREAD: the human's answer

@entry 2026-09-27-fr-03
  ANCHOR: A1
  WHAT: "A note on the approach"
  THREAD: none

@entry 2026-09-27-fr-04
  ANCHOR: A1
  WHAT: "backlog/alpha: DONE (the probe ran rc 0)"
  THREAD: none

@entry 2026-11-28-event-1795823394
  ANCHOR: A1
  WHAT: "FOLD START v4 fold-read scope=4 chunks=1 lanes=1 batch=one-or-more-chunks-per-entry :: {"v":4,"unit":"fold-read","epoch":"1795823394","scope":["2026-09-27-fr-01","2026-09-27-fr-02","2026-09-27-fr-03","2026-09-27-fr-04"],"carried":["2026-09-27-fr-02"],"chunks":[{"id":1,"anchor":"A1","lane":"fold-1795823394-1","kind":"TASK_DONE","first":1,"last":4,"from":"2026-09-27-fr-01","to":"2026-09-27-fr-04","count":4,"cap_split":false}],"lanes":["fold-1795823394-1"]}"
  GROUP: fold
  THREAD: none

@entry 2026-11-28-event-1795823395
  ANCHOR: A1
  WHAT: "Batch one: the kickoff and the note on the approach, the human's answer still awaited"
  GROUP: fr
  THREAD: none
  REF: "unit#fold-read/entry/2026-09-27-fr-01"
  REF: "unit#fold-read/entry/2026-09-27-fr-02"
  REF: "unit#fold-read/entry/2026-09-27-fr-03"
  REF: "unit#fold-read/entry/2026-09-27-fr-04"
  CLOSES: 2026-09-27-fr-01 2026-09-27-fr-03 (folded: consolidated)
  CLOSES: 2026-09-27-fr-04 (folded: consolidated)

@entry 2026-11-28-event-1795823396
  ANCHOR: A1
  WHAT: "FOLD FINISH v4 2026-11-28-event-1795823394 batches=1 covered=3 carried=1 open threads :: coverage zero; audit clean"
  GROUP: fold
  THREAD: none
  CLOSES: 2026-11-28-event-1795823394 (done: the v4 consolidation fold complete)
@anchor A2 2026-11-28

@entry 2026-09-27-fr-05
  ANCHOR: A2
  WHAT: "A note after the fold"
  THREAD: none
