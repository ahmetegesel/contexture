# Table 4: Hook points and what each hands

Step two, table 4 of the one wave, for unit `one-wave-records-and-commands`, task
`write-the-five-tables-and-stop-for-the-humans-look`.

- Ground for today: the code on main at `8dc45b2c`, read on 2026-12-25 from the root checkout.
- Ground for after the wave: the merged list of the ground pass ruled at A35, its part E default
  and its defaults in parts F to O, taken in the ruling entry
  `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`, finding
  `UNIT_VERBS_AS_SETTLED` (its hook-points line, amended at A39), the master's check of the five
  tables of 2026-12-25, entry
  `2026-12-25-the-masters-check-of-the-five-tables-six-things-off-against-the-design` (point ONE
  load pages and pairs, point SIX `scope-in-hand` and the docs nudge binding, and the machine-form
  answer for the nudge's JSON read, all provisional except point SIX, which the human ruled), and
  the human's ruling of 2026-12-25, entries
  `unit#unified-ecosystem/entry/2026-12-25-ruling-one-more-hook-point-a-scope-comes-in-hand-and-the-docs-reminder-binds-it`
  and `unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-word-the-hook-point-for-a-scope-coming-in-hand-is-ruled-by-the-human`:
  the human's Sounds good rules point SIX, so `scope-in-hand` and the docs binding that goes with
  it stand as human-ruled, no longer provisional; the other five points of the master's check
  (point ONE among them) and its smaller answers not taken back by the A40 rulings stand as the
  master wrote them, provisional,
  taking the place of the dispatcher's provisional answer on that point and open to be ruled
  otherwise by the human. The master's word of 2026-12-25, entry
  `unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-word-the-names-are-ruled-rhythms-the-acts-that-correct-the-lane-and-two-words`,
  and the A40 rulings it names that touch this table stand over it too: the rhythms ruling, entry
  `unit#unified-ecosystem/entry/2026-12-25-ruling-rhythms-are-records-the-twin-of-todays-with-two-new-commands`
  (a unit's stamp is one field set by the `--rhythm` flag, the stamp point and verb gone, the
  installer writes and removes an extension's rhythm records untraced), the lane ruling, entry
  `unit#unified-ecosystem/entry/2026-12-25-ruling-the-lane-is-the-twin-of-todays-a-brief-a-journal-and-a-report-with-three-commands`
  (a lane's report landing closes the parent's wait and fires no hook point, provisional), and the
  two-words ruling, entry
  `unit#unified-ecosystem/entry/2026-12-25-ruling-a-unit-is-closed-as-today-and-entry-and-journal-are-the-stored-words-the-names-walked`
  (a unit's ending act is `close` and its status active or closed; the hook point for a unit's
  close keeps today's name `close`, the master's reading, provisional, and the table's `unit-end`
  is withdrawn). Where a ruling and the master's check differ, the ruling stands.
- Every row carries its ruling or its named choice. A named choice is a question for the master
  with the dispatcher's provisional answer, collected in section 6. The work goes on with the
  provisional answer.
- Command spellings in the examples follow the table of commands as the human ruled the names on
  2026-12-25 (A40); the hook point names, their context pairs, and their firing rules are this
  table's subject.

## 1. The hook grammar and runner, shared by every row

A module manifest declares a hook on one line:

```
# hook: <point> [block] <program> [<arg>...]
```

Today's point names are `stamp`, `task-landing`, `close`, `load-pre`, `load-post`, `load-end`, and
`refresh`. Today's lifecycle names are `install`, `uninstall`, and `upgrade`. The manifest parser
refuses any other point and any `block` on a lifecycle name (`discovery.rs`, `hook()`).

After the wave the point names are `scope-in-hand`, `scope-concluded`, `scope-dropped`,
`scope-reopened`, `close`, `load-pre`, `load-post`, and `load-end`. The name `close` keeps today's
point name; the table's `unit-end` is withdrawn. The manifest parser refuses `task-landing`,
`stamp`, `refresh`, and `unit-end`, refuses a `block` word on `scope-in-hand`, and accepts
`close`. The `--rhythm` stamp flag fires no hook point: there is no stamp point after the wave,
and the stamp is one field on the unit's record (section 3).

The runner is `ctx _hooks <point> [<NAME> <value>]...` (`engine/src/hooks.rs`):

- It runs the workspace modules, then the extension modules in byte order; within each module its
  manifest lines run in manifest line order. Each program runs from the workspace root with stdout
  and stderr the caller's, so what a hook prints is part of the command's bytes. A point hook
  fired by a verb gets the null device as stdin: the loop's telling (`ctx-loop/src/hooks.rs`),
  `unit_verbs/load.rs`, and `unit_verbs/refresh.rs` start `_hooks` with `Stdio::null()`, and
  `hooks.rs` `run_upgrade` starts the upgrade hook with stdin null; a direct `ctx _hooks` run
  passes the caller's stdin through.
- Every point hook carries these names, overwriting what the caller exported:
  `CTX_HOOK_POINT=<point>`, `CTX_ROOT=<workspace root>`, `PWD=<workspace root>`,
  `CTX_BIN=<drawer binary>`, `LC_ALL=C`, `CTX_MODULE=<installed module name>`,
  `CTX_MODULE_DIR=<module folder>`, and `CTX_SCRATCH_ROOT=<the firing verb's scratch root, or
  the run's own when there is none>`. The runner removes only a scratch root it made itself; an
  inherited firing verb root under the drawer's tmp (a `verb.<pid>` folder) is passed through and
  not removed.
- Each handed pair is its own variable. A context name is a letter or underscore, then letters,
  digits, or underscores.
- A `block` hook that exits nonzero stops the point rc 1. The runner prints
  `hook blocked the point at <point>: <module>: <program> (rc=<n>)` and the command ends by its
  point's rule. A hook without `block` that exits nonzero prints
  `hook failed at <point>: <module>: <program> (rc=<n>); continuing` and the point goes on.
- A lifecycle name never carries `block`. A lifecycle hook that exits nonzero fails the act it sits
  in, with the act's own line and exit code. The one exception is a driver extension's install
  hook: when driver extensions return, it warns and the install stands; today driver extensions are
  off until the storage move is reworked, and an install refuses at either record format before
  any hook runs (section 2). The `scope-in-hand` point carries no `block`
  word either, by the human's ruling of 2026-12-25: it is a voice and no veto, and a nonzero hook
  prints `hook failed at scope-in-hand: <module>: <program> (rc=<n>); continuing` while the point
  goes on (section 3).

Today the core carries only `HookPoint::TaskLanding`, `HookPoint::Stamp`, and `HookPoint::Close` in
a `HookTell` on a plan (`ctx-core/src/contract.rs`); the app tells those through the loop's telling
(`ctx-loop/src/hooks.rs`). `load-pre`, `load-post`, `load-end`, and `refresh` are started directly
by the app with the drawer's own ctx.

## 2. Today on main `8dc45b2c`: the seven point hooks

| Point | Who fires it today | When it fires | Context it hands, with one example | Block behavior | Pinned example |
|---|---|---|---|---|---|
| `stamp` | `ctx unit stamp <unit>`; core `sessions.rs` `decide_stamp` emits `HookTell::Stamp`; `unit_verbs/stamp.rs` tells it | After the landing, before the transition line and any warning | `CTX_UNIT=<unit>`, `CTX_ANCHOR=<new anchor>`; `CTX_HOOK_POINT=stamp CTX_UNIT=piano-at-forty CTX_ANCHOR=A4` | Block ends the command rc 1 with `ERROR: stamp point failed (block hook)`; the write already landed. Plain warns and goes on | `ctx unit stamp piano-at-forty` hands `CTX_UNIT=piano-at-forty` and `CTX_ANCHOR=A4` |
| `task-landing` | `ctx unit task add`, `start`, `complete`, `reopen`, and `drop` (`update`, `list`, and `show` fire none); core `tasks.rs` `landing_hook()` | After the answer text is printed, before the notice and exit rule | `CTX_UNIT=<unit>`, `CTX_ACT=add|start|complete|reopen|drop`, `CTX_SLUGS=<task slug>`; `CTX_HOOK_POINT=task-landing CTX_UNIT=piano-at-forty CTX_ACT=start CTX_SLUGS=left-hand` | Block keeps the answer and the write, ends the command rc 1 with `ERROR: task-landing point failed (block hook)`. Plain warns and goes on | `ctx unit task start piano-at-forty left-hand` hands `CTX_ACT=start` and `CTX_SLUGS=left-hand` |
| `close` | `ctx unit close <unit>`; core `sessions.rs` `decide_close` emits `HookTell::Close`; `unit_verbs/close.rs` tells it | After the close view's warnings and the CLOSED line are printed | `CTX_UNIT=<unit>`; `CTX_HOOK_POINT=close CTX_UNIT=piano-at-forty` | Block ends the command rc 1 with `ERROR: close point failed (block hook)`; the unit is already closed. Plain warns and goes on | `ctx unit close piano-at-forty` hands `CTX_UNIT=piano-at-forty`. After the wave the point keeps this name `close` and the verb stays the act, now requiring `--outcome` (the draft's `end` name is withdrawn; any call without an outcome refuses rc 1 naming `--outcome`, MCHECK answer five) |
| `load-pre` | `ctx unit load <unit> [<page>]`, main form only, every page (`unit_verbs/load.rs` `pages_main`); the refs form fires no point | Before the page's banner (`LOAD INCOMPLETE` or `LOAD COMPLETE`) is printed | `CTX_UNIT=<unit>`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE=<page>`; `CTX_HOOK_POINT=load-pre CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` | Block ends rc 1 with `ERROR: load-pre point failed (block hook)`; nothing of the page is printed. Plain warns and the page prints | `ctx unit load piano-at-forty` page 1 hands `CTX_LOAD_FORM=main` and `CTX_LOAD_PAGE=1` |
| `load-post` | Same command and form, every page; started directly by `pages_main` | After the page's banner is printed, before the map and the page body | Same three names; `CTX_HOOK_POINT=load-post CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` | Block ends rc 1 with `ERROR: load-post point failed (block hook)`; the banner is already printed. Plain warns and the page prints | `ctx unit load piano-at-forty` page 1 hands `CTX_LOAD_FORM=main` and `CTX_LOAD_PAGE=1` |
| `load-end` | Same command and form, last page only; started directly by `pages_main` | After the last page and the `load complete: pages N/N` line are printed | Same three names; `CTX_HOOK_POINT=load-end CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=2` | Block ends rc 1 with `ERROR: load-end point failed (block hook)`; the page is already printed. Plain warns | `ctx unit load piano-at-forty 2` on a two page load hands `CTX_LOAD_PAGE=2` |
| `refresh` | `ctx unit refresh <unit>` (`unit_verbs/refresh.rs`), after the board and the audit output | After the board and the audit have printed, one child `ctx _hooks refresh CTX_UNIT <unit>` | `CTX_UNIT=<unit>`; `CTX_HOOK_POINT=refresh CTX_UNIT=piano-at-forty` | Block fails the verb only when the audit was clean (its rc becomes 1); a red audit keeps its rc. Plain warns and goes on | `ctx unit refresh piano-at-forty` hands `CTX_UNIT=piano-at-forty` |

### Today's lifecycle names

| Lifecycle name | Who fires it today | Context it hands, with one example | Block or fail behavior | Pinned example |
|---|---|---|---|---|
| `install` | `ctx extension install` and the install path of `ctx extension update` (`package/install.rs`); per module manifest line `lifecycle(&md, b"install")`, then the extension part `hooks/install` | Module part hook: `CTX_ROOT`, `CTX_EXTENSION_ROOT`, `CTX_EXTENSION_NAME`, `CTX_EXTENSION_VERSION`, `CTX_BIN`, `LC_ALL=C`, `CTX_MODULE`, `CTX_MODULE_DIR`; extension hook has neither `CTX_MODULE` nor `CTX_MODULE_DIR`; no `CTX_HOOK_POINT`; example for docs: `CTX_EXTENSION_NAME=docs-discipline CTX_EXTENSION_VERSION=1.15.1 CTX_MODULE=docs CTX_MODULE_DIR=/Users/ahmetegesel/Projects/contexture/.contexture/extensions/modules/docs` | No `block` word. Nonzero module hook fails the install rc 2 with `the '<module>' module's install hook failed (rc <n>); the overlay and its record are in place`; nonzero extension hook fails rc 2 for a feature extension; driver extensions are off until the storage move is reworked, so an install of one refuses at either record format before any hook runs and when they return its extension hook warns and the install stands | `ctx extension install docs-discipline` runs `bin/docs lifecycle install` with `CTX_MODULE=docs` and `CTX_ROOT` the workspace root |
| `uninstall` | `ctx extension uninstall <extension>` (`package/uninstall.rs`); extension `hooks/uninstall` first, then module manifest `lifecycle(&md, b"uninstall")` | Same as `install`; example for docs: `CTX_ROOT=/Users/ahmetegesel/Projects/contexture CTX_EXTENSION_NAME=docs-discipline CTX_MODULE=docs` | No `block` word. Nonzero extension or module hook fails the uninstall rc 2 with `the '<name>' extension's uninstall hook failed (rc <n>); nothing removed` or `the '<module>' module's uninstall hook failed (rc <n>); nothing removed` | `ctx extension uninstall docs-discipline` runs `bin/docs lifecycle uninstall` with `CTX_EXTENSION_NAME=docs-discipline` |
| `upgrade` | `ctx migrate` at its extension-data-format step, when a module's declared `# data-format:` is higher than its install record's and its manifest carries a `# hook: upgrade` line (`migrate.rs` `plan_formats`, `extension_formats`, `hooks.rs` `run_upgrade`); a rise with no upgrade hook refuses rc 1 naming the missing line; manifest lines `lifecycle(&nd, b"upgrade")` in manifest line order | `CTX_HOOK_POINT=upgrade`, `CTX_ROOT`, `PWD`, `CTX_BIN`, `LC_ALL=C`, `CTX_MODULE`, `CTX_MODULE_DIR`; no `CTX_SCRATCH_ROOT`; no `CTX_EXTENSION_*`. Today `ctx migrate` sets `CTX_STORAGE_MOVE` in its own process environment while the freeze is held (`Freeze::take`) and removes it when the freeze releases successfully (`Freeze::release`) before the extension-data-format step, so the normal hook does not inherit it; only a failed release leaves it in migrate's environment, or a caller exported it. Example: `CTX_HOOK_POINT=upgrade CTX_MODULE=docs CTX_MODULE_DIR=/Users/ahmetegesel/Projects/contexture/.contexture/extensions/modules/docs` | No `block` word. A nonzero hook returns it and migrate refuses rc 1 with `the upgrade hook of module '<module>' failed (rc <n>); its data is backed up under <backup>/extensions/<module>, and the step is not stamped, so a rerun resumes` | No shipped module declares above its record today, so no upgrade hook runs today; a module whose install record reads 1 and manifest declares 2 without `# hook: upgrade` refuses rc 1 `module 'docs' declares data format 2 but its install record reads 1, and it carries no '# hook: upgrade' line; declare the hook or restore the number`; with `# hook: upgrade bin/docs lifecycle upgrade` it hands `CTX_HOOK_POINT=upgrade` and `CTX_MODULE=docs` |

## 3. After the wave: the hook points and the lifecycle names

### Ruled changes

- Ruling (A35 merged list part E default, taken in the A35 ruling and finding
  `UNIT_VERBS_AS_SETTLED`, amended by the A40 two-words ruling): a scope concluded, dropped, or
  reopened in the place of task landing; a unit's close keeps today's point name `close` (the
  table's `unit-end` is withdrawn; the master's reading, provisional), the act being `ctx unit
  close <unit> --outcome=...`; load end kept; stamp and refresh gone; the list is a public
  contract.
- Ruling (A35 merged list part F default, amended by the A40 two-words ruling and the one alias
  rule): today's `stamp`, `refresh` answer rc 0 with one line saying they are gone and why;
  today's `ctx unit close` stays the act, now requiring `--outcome` (the draft's `end` name is
  withdrawn), and any call without an outcome refuses rc 1 naming `--outcome` (MCHECK answer
  five); today's verbs stay quiet aliases.
- Ruling (A40 rhythms ruling, points one, four, and five, and the master's word that carries it):
  a unit's stamp is one field on the unit's record (`rhythm_stamp`, provisional name: the rhythm's
  name, the step's number, and its gate) carried by today's `--rhythm="<name> <N> <GATE>"` flag on
  any act of `ctx unit` that writes into the unit and on a lane's delegate, checked as today
  against the rhythm copy in effect, the answer printing the next gate; `ctx rhythm current
  <unit>` reads that field; the earlier stamps stay in the unit's history. The stamp point, the
  `stamp` verb, and the `--gate`, `--yes`, and `--piece` flags leave: gates and the human's yes
  stay a step's own words and the laws, nothing stored; `ctx unit rhythm`, `ctx unit gate`, and
  `ctx unit word` do not exist; the `--rhythm` stamp flag fires no hook point.
- Ruling (A40 rhythms ruling, point two): an extension's rhythms are written as records of the
  rhythm module's container by the installer on install and update and removed by its uninstall,
  untraced in this wave like the declarations the installer writes; the write or removal fires no
  hook point. The docs extension's two rhythms become records the same way (section 4; table 5
  section 2.2 rule 1 and W9).
- Ruling (A40 lane ruling, with its master's reading, provisional): a lane is one record inside
  its unit with its brief, its report, and the scope it was handed from, and its journal entries
  inside it; it has no status, no conclude, and no reopen, so `scope-concluded` fires on a scope's
  conclusion only. A lane's report landing closes the parent's wait as arrived, naming where the
  report is read, and fires no hook point (Q9).
- Ruling (A40 two-words ruling): a unit's ending act is `close`, today's word, and its status is
  active or closed, said the same in storage, in the load, and in refusals; `entry` and `journal`
  are the stored words; the hook point for a unit's close keeps today's name `close` (the master's
  reading, provisional; Q10).
- Ruling (A33 part 7, docs conversion; A35 ruling on the docs extension): the docs extension
  declares data format 1 before the wave and raises it in the wave, so migrate runs its upgrade
  hook; the upgrade hook converts under migrate and hands its record writes back, and migrate lands
  them with the freeze pass held as a value, no hook told the pass and no write made by a child.
- Ruling (A33 part 7, migrate's machinery): the freeze's pass is a value for the migration's writes
  alone; the migration tells no hooks. The ruling's "tells no hooks" means the migration fires no
  point hook; its extension-data-format step still runs a module's upgrade lifecycle hook (Q4, Q7).
- Master's answer (2026-12-25, point ONE, provisional, taking the place of the dispatcher's
  provisional answer on Q3): the load keeps its pages as today, `ctx unit load <unit> [<page>]`, a
  page ending only where its budget ends, the new sections in the draft's order, a lane's load
  likewise; `load-end` fires after the last page with today's pairs; `load-pre` and `load-post`
  stay as today. The five points finding `UNIT_VERBS_AS_SETTLED` enumerates are what changes, not
  a closed list. The answer rests on the human's verdicts of 2026-12-06 (finding
  `LOAD_RULES_AS_THE_HUMAN_SETTLED_THEM`): no whole form of the load, and pages filled to their
  budget (finding `RECORD_LOAD_AND_WINDOW_FLOOR` as amended by it).
- Human's ruling (2026-12-25, Sounds good, ruling the master's answer point SIX no longer
  provisional and amending the A35 part E default): one more point, `scope-in-hand`, fired after
  the write has landed when a scope is begun in hand, turned to, or turned in hand by ctx itself
  because work landed in it, a voice and no veto with no block word, handing the unit and the
  scope; the docs extension binds `scope-in-hand` and `load-end`, and no longer a scope's
  conclusion, its reminder speaking as work begins as it does at a task's start today. The A35
  default named a scope concluded, dropped, or reopened in place of task landing and left out a
  scope coming in hand; `scope-concluded`, `scope-dropped`, `scope-reopened`, `close`, and
  `load-end` stand beside `scope-in-hand` as ruled, the name `close` keeping today's name for the
  unit's close (the master's reading, provisional). The name `scope-in-hand` stands among the
  ruled names at A40 (stored words); the master's reading of the yes, not ruled, is that it fires
  on all three ways a scope comes in hand.
- Master's answer (2026-12-25, the machine form, question 5, provisional): `--json` stays wherever
  today's verb has it, `get`, what refers, and the lists of scopes and findings among them; the
  docs nudge reads the scopes in hand as JSON data through that form and parses no printed text.

### The point names after the wave

The point names are ruled: `scope-in-hand` by the human's ruling of 2026-12-25 (Sounds good,
ruling the master's answer point SIX no longer provisional), and `scope-concluded`,
`scope-dropped`, and `scope-reopened` at A40 names as ruled (the stored words of the master's
word); `close` keeps today's point name as the master's reading (provisional, Q10). The human's
ruling also names `scope-in-hand`'s firing on all three ways a scope comes in hand and its voice
with no veto; the master's provisional answer point ONE names the paged load's pairs; the A40
two-words ruling names the unit's ending act `close`. Only the context pairs the scope points hand
stay the table's named choice (Q1 and Q2 in section 6); the `close` point name stays provisional
(Q10). A lane's report landing fires no hook point (provisional, Q9).

| Point after | Change | Fires when | Block or warn | Ruling or named choice | Pinned example |
|---|---|---|---|---|---|
| `scope-in-hand` | New (human's ruling of 2026-12-25, ruling the master's answer point SIX no longer provisional, amending the A35 part E default) | Fired after the write has landed when a scope is begun in hand, turned to, or turned in hand by ctx itself because work landed in it: `ctx unit scope begin <unit> <scope>` without a later mark, `ctx unit scope turn-to <unit> <scope>`, and an act that turns a waiting scope in hand by ctx itself (a plan edit, including the tick-taking scope update `ctx unit scope update --part=plan --line=<N> --set=unticked` that follows the plan edit's turning rule (commands Q48, provisional), a part begun in it, a finding settled in it, or a delegate from it; a waiting scope concluded directly does not turn in hand and does not fire this point, telling `scope-concluded` alone, MCHECK answer four; MC4a 7e0def05); a plain note does not move it | No `block` word: a voice and no veto; a nonzero hook prints `hook failed at scope-in-hand: <module>: <program> (rc=<n>); continuing` and the point goes on; the write has already landed; a manifest line carrying a `block` word on `scope-in-hand` is refused at parse | Human's ruling of 2026-12-25 (Sounds good, ruling the master's answer point SIX no longer provisional, amending the A35 part E default); `UNIT_VERBS_AS_SETTLED` amended at A39 says a hook point is a voice and no veto, fired after the write has landed on all three ways; `UNIT_VERBS_AS_SETTLED` amended by ruling D at A35 names the acts that turn a waiting scope in hand; MCHECK answer four removed a waiting scope's conclusion from the turning acts and from this point; name ruled by the human's ruling of 2026-12-25 and at A40 (stored words); pairs `CTX_UNIT` and `CTX_SCOPE` (Q1/Q2) | `ctx unit scope turn-to piano-at-forty left-hand` hands `CTX_HOOK_POINT=scope-in-hand CTX_UNIT=piano-at-forty CTX_SCOPE=left-hand` |
| `scope-concluded` | In the place of `task-landing` | After a scope's conclusion lands and its answer is printed (`ctx unit scope conclude <unit> <scope>`); a scope's conclusion only, a lane having no conclude under the A40 lane ruling | `block` allowed; block keeps the answer and the write and ends rc 1 with `ERROR: scope-concluded point failed (block hook)`; plain warns and goes on | Ruling A35 part E names "a scope concluded, dropped, or reopened" in place of task landing; name ruled at A40 (stored words); the pairs are Q1/Q2; the human's ruling of 2026-12-25 keeps the point ruled beside `scope-in-hand` and moves the docs nudge to `scope-in-hand` | `ctx unit scope conclude piano-at-forty left-hand --outcome='bars 1 to 16 at 72 bpm three days running'` hands `CTX_HOOK_POINT=scope-concluded CTX_UNIT=piano-at-forty CTX_SCOPE=left-hand` |
| `scope-dropped` | In the place of `task-landing` | After a scope's drop lands and its answer is printed (`ctx unit scope drop <unit> <scope>`) | Same as `scope-concluded` with its own point name; plain warns and goes on | Ruling A35 part E; name ruled at A40 (stored words); the pairs are Q1/Q2; ruled beside `scope-in-hand` by the human's ruling of 2026-12-25 | `ctx unit scope drop piano-at-forty nocturne --why='the human files it later'` hands `CTX_HOOK_POINT=scope-dropped CTX_UNIT=piano-at-forty CTX_SCOPE=nocturne` |
| `scope-reopened` | In the place of `task-landing` | After a scope's reopen lands and its answer is printed (`ctx unit scope reopen <unit> <scope>`) | Same as `scope-concluded` with its own point name; plain warns and goes on | Ruling A35 part E; name ruled at A40 (stored words); the pairs are Q1/Q2; ruled beside `scope-in-hand` by the human's ruling of 2026-12-25 | `ctx unit scope reopen piano-at-forty choir-favour --changed='dropped in December to pause for the winter; the human picks it up now'` hands `CTX_HOOK_POINT=scope-reopened CTX_UNIT=piano-at-forty CTX_SCOPE=choir-favour` |
| `close` | Kept, today's name `close` (the table's `unit-end` is withdrawn; the master's reading, provisional) | After a unit's close lands and its answer is printed (`ctx unit close <unit> --outcome='the left hand plays bars 1 to 16 at 72 bpm three days running'`) | `block` allowed; block keeps the answer and the write and ends rc 1 with `ERROR: close point failed (block hook)`; plain warns and goes on | Ruling A35 part E amended by the A40 two-words ruling, which names the act `close`; the master's word keeps today's name `close` (provisional); ruled beside `scope-in-hand` by the human's ruling of 2026-12-25; the point name is Q10 (provisional) and the pairs are Q1/Q2 | `ctx unit close piano-at-forty --outcome='the left hand plays bars 1 to 16 at 72 bpm three days running'` hands `CTX_HOOK_POINT=close CTX_UNIT=piano-at-forty` |
| `load-pre` | Kept as today (master's answer point ONE, provisional) | Before the page's banner (`LOAD INCOMPLETE` or `LOAD COMPLETE`) is printed, on every page of the paged load, main form and lane load alike (`ctx unit load <unit> [<page>]`; the refs form fires no point) | `block` allowed; block ends rc 1 with `ERROR: load-pre point failed (block hook)`; nothing of the page is printed. Plain warns and the page prints | Master's answer point ONE, provisional (Q3 answered: the five points are what changes, not a closed list); pairs as today | `ctx unit load piano-at-forty` page 1 hands `CTX_HOOK_POINT=load-pre CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` |
| `load-post` | Kept as today (master's answer point ONE, provisional) | After the page's banner is printed, before the map and the page body, on every page of the paged load | `block` allowed; block ends rc 1 with `ERROR: load-post point failed (block hook)`; the banner is already printed. Plain warns and the page prints | Master's answer point ONE, provisional; pairs as today | `ctx unit load piano-at-forty` page 1 hands `CTX_HOOK_POINT=load-post CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` |
| `load-end` | Kept; fires after the last page (master's answer point ONE, provisional; standing as ruled beside `scope-in-hand` by the human's ruling of 2026-12-25) | After the last page and the `load complete: pages N/N` line are printed (`ctx unit load <unit> [<page>]`; a lane's load likewise) | `block` allowed; block ends rc 1 with `ERROR: load-end point failed (block hook)`; the page is already printed. Plain warns | Master's answer point ONE, provisional: load-end fires after the last page with today's pairs (`CTX_UNIT`, `CTX_LOAD_FORM`, `CTX_LOAD_PAGE`); a page ends only where its budget ends | `ctx unit load piano-at-forty 2` on a two page load hands `CTX_HOOK_POINT=load-end CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=2` |
| `stamp` | Gone | Never fires; a manifest line naming it is refused at parse with the point list in the error | Not applicable | Ruling A35 part E: stamp gone; part F and the A40 rhythms ruling: the stamp is one field on the unit's record set by the `--rhythm` flag on an act that writes into the unit and read by `ctx rhythm current`, and `ctx unit stamp` answers rc 0 with one line naming the `--rhythm` flag and `ctx rhythm current` | `ctx unit stamp piano-at-forty` answers rc 0 with its one line and starts no hook; `# hook: stamp bin/m lifecycle stamp` is refused at parse |
| `refresh` | Gone | Never fires; a manifest line naming it is refused at parse with the point list in the error | Not applicable | Ruling A35 part E: refresh gone; part F: `ctx unit refresh` answers rc 0 with one line saying it is gone and why | `ctx unit refresh piano-at-forty` answers rc 0 with its one line and starts no hook; `# hook: refresh bin/m lifecycle refresh` is refused at parse |

`task-landing` is gone with its replacements; a manifest line naming it is refused at parse, as
are `stamp`, `refresh`, and the withdrawn `unit-end`. `close` stays: today's point name is kept
for the unit's close (the master's reading, provisional; Q10), and the act is `ctx unit close
<unit> --outcome=...`. The master's answer to Q3 (point ONE, 2026-12-25, provisional) settles
that the five points finding `UNIT_VERBS_AS_SETTLED` enumerate are what changes, not a closed
list: `load-pre`, `load-post`, and `load-end` stay as today over the paged load, with
`CTX_LOAD_FORM` and `CTX_LOAD_PAGE` still handed, and the page pairs remain in the point
contract. The human's ruling of 2026-12-25 rules `scope-in-hand` and the docs binding that goes
with it; `scope-concluded`, `scope-dropped`, `scope-reopened`, and `close` stand ruled by A35
part E as amended by the A40 two-words ruling beside it, and `load-end` stands beside it as
ruled. The points after the wave are `scope-in-hand`, `scope-concluded`, `scope-dropped`,
`scope-reopened`, `close`, `load-pre`, `load-post`, and `load-end`.

### What each point hands after the wave

Every point row also carries the common point runner names of section 1. The pair table below
pins the point-specific names and values and says what each no longer hands.

| Point | Context pairs and example values | What it no longer hands | Pinned example |
|---|---|---|---|
| `scope-in-hand` | `CTX_UNIT=<unit>`, `CTX_SCOPE=<scope slug>`; `CTX_HOOK_POINT=scope-in-hand CTX_UNIT=piano-at-forty CTX_SCOPE=left-hand` | No `CTX_ACT` and no `CTX_SLUGS`; no task-landing point; no `block` word (a voice and no veto); handed after the write has landed, alike on a scope begun in hand, turned to, and turned in hand by ctx itself; a waiting scope concluded directly fires `scope-concluded` alone (MCHECK answer four) | `ctx unit scope turn-to piano-at-forty left-hand` hands `CTX_UNIT=piano-at-forty CTX_SCOPE=left-hand` |
| `scope-concluded` | `CTX_UNIT=<unit>`, `CTX_SCOPE=<scope slug>`; `CTX_HOOK_POINT=scope-concluded CTX_UNIT=piano-at-forty CTX_SCOPE=left-hand` | No `CTX_ACT` and no `CTX_SLUGS`; no act value `add`, `start`, `complete`, `reopen`, or `drop`; no task-landing point; a scope's conclusion only, a lane having no conclude and a lane's report landing firing no hook point (provisional, Q9) | `ctx unit scope conclude piano-at-forty left-hand --outcome='bars 1 to 16 at 72 bpm three days running'` hands `CTX_UNIT=piano-at-forty CTX_SCOPE=left-hand` |
| `scope-dropped` | `CTX_UNIT=<unit>`, `CTX_SCOPE=<scope slug>`; `CTX_HOOK_POINT=scope-dropped CTX_UNIT=piano-at-forty CTX_SCOPE=nocturne` | Same as `scope-concluded` | `ctx unit scope drop piano-at-forty nocturne --why='the human files it later'` hands `CTX_UNIT=piano-at-forty CTX_SCOPE=nocturne` |
| `scope-reopened` | `CTX_UNIT=<unit>`, `CTX_SCOPE=<scope slug>`; `CTX_HOOK_POINT=scope-reopened CTX_UNIT=piano-at-forty CTX_SCOPE=choir-favour` | Same as `scope-concluded` | `ctx unit scope reopen piano-at-forty choir-favour --changed='dropped in December to pause for the winter; the human picks it up now'` hands `CTX_UNIT=piano-at-forty CTX_SCOPE=choir-favour` |
| `close` | `CTX_UNIT=<unit>`; `CTX_HOOK_POINT=close CTX_UNIT=piano-at-forty` | No `unit-end` point; it hands no outcome and no reason (both stay in the record); no new pair beyond `CTX_UNIT` | `ctx unit close piano-at-forty --outcome='the left hand plays bars 1 to 16 at 72 bpm three days running'` hands `CTX_UNIT=piano-at-forty` |
| `load-pre` | `CTX_UNIT=<unit>`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE=<page>`; `CTX_HOOK_POINT=load-pre CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` | No `CTX_ACT` or `CTX_SLUGS`; no `task-landing` point | `ctx unit load piano-at-forty` page 1 hands `CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` |
| `load-post` | `CTX_UNIT=<unit>`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE=<page>`; `CTX_HOOK_POINT=load-post CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` | Same as `load-pre` | `ctx unit load piano-at-forty` page 1 hands `CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` |
| `load-end` | `CTX_UNIT=<unit>`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE=<last page>`; `CTX_HOOK_POINT=load-end CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=2` | No `CTX_ACT` or `CTX_SLUGS`; today's three names stay, the form and the page included | `ctx unit load piano-at-forty 2` on a two page load hands `CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=2` |
| `stamp` | Gone; no pair is handed | No `CTX_ANCHOR` and no `CTX_UNIT` from a stamp point; `CTX_ANCHOR` leaves the hook vocabulary with the point | `ctx unit stamp piano-at-forty` fires no hook and hands nothing |
| `refresh` | Gone; no pair is handed | No `CTX_UNIT` from a refresh point | `ctx unit refresh piano-at-forty` fires no hook and hands nothing |

### The context names after the wave

| Name | Value | Handed by | Example |
|---|---|---|---|
| `CTX_HOOK_POINT` | The point or lifecycle name being told | Every point hook; also `upgrade` today and after | `CTX_HOOK_POINT=scope-concluded` |
| `PWD` | Workspace root | Every point hook and the `upgrade` hook; `install` and `uninstall` do not set it | `PWD=/Users/ahmetegesel/Projects/contexture` |
| `CTX_ROOT` | Workspace root | Every point hook; every extension lifecycle, module part, and driver hook | `CTX_ROOT=/Users/ahmetegesel/Projects/contexture` |
| `CTX_BIN` | The drawer's binary to start | Every point hook; every extension lifecycle, module part, and driver hook | `CTX_BIN=/Users/ahmetegesel/.local/bin/ctx` |
| `LC_ALL` | `C` | Every point hook; every extension lifecycle, module part, and driver hook | `LC_ALL=C` |
| `CTX_MODULE` | Installed module name | Every point hook and every module part hook; not the extension part hook or a driver hook | `CTX_MODULE=docs` |
| `CTX_MODULE_DIR` | Module folder | Same as `CTX_MODULE` | `CTX_MODULE_DIR=/Users/ahmetegesel/Projects/contexture/.contexture/extensions/modules/docs` |
| `CTX_SCRATCH_ROOT` | The firing verb's scratch root under the drawer's tmp (a `verb.<pid>` folder); the run's own when there is none; the runner removes only its own | Every point hook; `upgrade` has none | `CTX_SCRATCH_ROOT=/Users/ahmetegesel/Projects/contexture/.contexture/tmp/verb.48731` |
| `CTX_UNIT` | Unit slug | `scope-in-hand`, `scope-concluded`, `scope-dropped`, `scope-reopened`, `close`, `load-pre`, `load-post`, `load-end` | `CTX_UNIT=piano-at-forty` |
| `CTX_SCOPE` | Scope slug | `scope-in-hand`, `scope-concluded`, `scope-dropped`, `scope-reopened` | `CTX_SCOPE=left-hand` |
| `CTX_LOAD_FORM` | `main` | `load-pre`, `load-post`, `load-end` | `CTX_LOAD_FORM=main` |
| `CTX_LOAD_PAGE` | The page number, 1 to N | `load-pre`, `load-post`, `load-end` | `CTX_LOAD_PAGE=1` |
| `CTX_EXTENSION_ROOT` | The extension's source folder | `install`, `uninstall`, and driver hooks | `CTX_EXTENSION_ROOT=/Users/ahmetegesel/Projects/contexture/extensions/docs-discipline` |
| `CTX_EXTENSION_NAME` | Extension name | `install`, `uninstall`, and driver hooks | `CTX_EXTENSION_NAME=docs-discipline` |
| `CTX_EXTENSION_VERSION` | Extension version | `install`, `uninstall`, and driver hooks | `CTX_EXTENSION_VERSION=1.16.1` |

`CTX_ACT`, `CTX_SLUGS`, `CTX_ANCHOR`, `CTX_DIR`, `CTX_EXTENSION_INSTALL`, and `CTX_PACKAGE_*`
are not handed to point hooks after the wave. The driver hook names `CTX_DRIVER`,
`CTX_DRIVER_DIRECTION`, `CTX_DRIVER_OLD_COPY`, and `CTX_DRIVER_BACKUP` are not handed to point
hooks either; driver hooks still receive them today (`package/driver.rs`), and no ruling removes
them, so they stay on driver hooks after the wave; driver extensions are off until the storage
move is reworked, so an install of one refuses at either record format before any hook runs and
no driver hook runs today. `CTX_ACT` and `CTX_SLUGS` leave with
`task-landing`; `CTX_ANCHOR` leaves with `stamp`; `CTX_LOAD_FORM` and `CTX_LOAD_PAGE` stay with the
paged load (master's answer point ONE, Q3 answered). The `--rhythm` stamp flag fires no hook point:
a stamp writes one field on the unit's record and is read by `ctx rhythm current` (A40 rhythms
ruling, point four).

### The lifecycle names after the wave

| Lifecycle name | Change | Fires when | Context and what it no longer hands | Block or fail | Ruling or named choice | Pinned example |
|---|---|---|---|---|---|---|
| `install` | Kept | As today: `ctx extension install` and the install path of `ctx extension update` | Same env as today; nothing removed; no `CTX_HOOK_POINT`; install and uninstall do not set `PWD`. Beside the extension's hook lines the installer writes the extension's rhythm files as records of the rhythm module's container keyed `<extension>/<name>`, untraced in this wave like the declarations it writes (A40 rhythms ruling, point two); that write fires no hook point | As today: no `block` word; nonzero module or extension hook fails rc 2; driver extensions are off until the storage move is reworked, so an install of one refuses at either record format before any hook runs and when they return its extension hook warns and the install stands | Rulings leave the lifecycle names; the docs extension's install behavior follows the A33 part 7 ruling (section 4; Q8); the installer's rhythm records are ruled at A40 point two (table 5 section 2.2 rule 1 and W9) | `ctx extension install docs-discipline` hands `CTX_EXTENSION_NAME=docs-discipline CTX_MODULE=docs` |
| `uninstall` | Kept | As today: `ctx extension uninstall` | Same env as today; nothing removed; no `CTX_HOOK_POINT`; install and uninstall do not set `PWD`. The installer removes the extension's rhythm records, untraced in this wave like the declarations it writes (A40 rhythms ruling, point two); that removal fires no hook point | As today: no `block` word; nonzero fails rc 2 `nothing removed` | Rulings leave the lifecycle names; the installer's rhythm records are ruled at A40 point two | `ctx extension uninstall docs-discipline` hands `CTX_EXTENSION_NAME=docs-discipline CTX_MODULE=docs` |
| `upgrade` | Kept as a name; its pass rule changed by ruling | `ctx migrate` at its extension-data-format step (`records-2`, `extension-data-format`, `record-format`, `records-cleanup`), declared data format higher than the install record's, with a `# hook: upgrade` line; the hook runs under the held freeze and its record writes are handed back and landed before the format switch | Same names as today (`CTX_HOOK_POINT=upgrade`, `CTX_ROOT`, `PWD`, `CTX_BIN`, `LC_ALL=C`, `CTX_MODULE`, `CTX_MODULE_DIR`); no `CTX_STORAGE_MOVE` environment token exists at all: the freeze pass is a value handed to the shared logic, and the hook holds no write authority; its record writes are handed back on stdout as one list per doc in the private door's wire form (table 3; Q4; docs-containers NC17), captured and landed by migrate through the shared record door (`data_door::migrate`) with the freeze token as a value, stderr relayed; a preview dry run starts the hook in a scratch copy of `.contexture` under `.contexture/tmp/migrate-preview-<pid>-<module>` with `CTX_MIGRATE_DRY_RUN=1`, relays its issues on stderr and removes the copy (MC7 2186bb8a) | No `block` word; a nonzero hook ends it and migrate refuses rc 1 with `the upgrade hook of module '<module>' failed (rc <n>); its data is backed up under <backup>/extensions/<module>, and the step is not stamped, so a rerun resumes`; a refused landing leaves the step unstamped and `record.format: 1`, so a rerun resumes | Ruling A35 part A: no hook told the freeze pass and no write made by a child; A33 part 7: the hook converts and hands record writes back, migrate lands them; the remaining context names are named choice Q4; Q7 is answered by step six: the format-1 gate admits the upgrade hook's private reads (`root`, `get`, `list`, `scan`, `search`) under `CTX_HOOK_POINT=upgrade` while the freeze is held | `ctx migrate` with docs at record 1 and manifest 2 with `# hook: upgrade bin/docs lifecycle upgrade` runs the hook with `CTX_HOOK_POINT=upgrade CTX_MODULE=docs`; after the wave no `CTX_STORAGE_MOVE` exists (today the successful release before the hook removes it) |

## 4. The docs extension binding

### Today on main

The docs module file (`extensions/docs-discipline/.contexture/extensions/modules/docs/module`,
version 1.15.1, data format 1) declares four hook lines:

```
# hook: task-landing bin/docs lifecycle task-landing
# hook: load-end bin/docs lifecycle load-end
# hook: install bin/docs lifecycle install
# hook: uninstall bin/docs lifecycle uninstall
# data-format: 1
```

Its lifecycle program (`extensions/docs-discipline/rust/crates/docs/src/lifecycle.rs`) answers
`lifecycle task-landing|load-end|install|uninstall|probe`.

| Hook line today | What it is handed, with one example | What it does today | Pinned example |
|---|---|---|---|
| `# hook: task-landing bin/docs lifecycle task-landing` | `CTX_HOOK_POINT=task-landing CTX_UNIT=piano-at-forty CTX_ACT=start CTX_SLUGS=left-hand` | Acts only when `CTX_ACT=start` and `CTX_UNIT` and `CTX_SLUGS` are set; runs `ctx docs nudge piano-at-forty --task=left-hand`; other task acts exit 0 | `ctx unit task start piano-at-forty left-hand` runs `bin/docs lifecycle task-landing`, which runs `ctx docs nudge piano-at-forty --task=left-hand` |
| `# hook: load-end bin/docs lifecycle load-end` | `CTX_HOOK_POINT=load-end CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=1` | Runs `ctx docs nudge piano-at-forty`; the nudge parses `ctx unit task list piano-at-forty --status=progress` for `[IN_PROGRESS] ` lines and each scope's `@task` block from `ctx unit get` | `ctx unit load piano-at-forty` page 1 runs `ctx docs nudge piano-at-forty` and reads task text |
| `# hook: install bin/docs lifecycle install` | `CTX_ROOT=/Users/ahmetegesel/Projects/contexture CTX_EXTENSION_NAME=docs-discipline CTX_EXTENSION_VERSION=1.15.1 CTX_MODULE=docs CTX_MODULE_DIR=/Users/ahmetegesel/Projects/contexture/.contexture/extensions/modules/docs` | Requires `CTX_ROOT` (else prints `docs install: CTX_ROOT is not set (the package installer exports it)` and returns rc 2); asks readiness and prints the partial-readiness warning naming the probe's line only when readiness is 3 (no git or not a repository); asks the private doorway `_data root` through `CTX_BIN` and returns 0 at once when the driver answers no folder (empty root, doorway refusal, or no runtime); then runs `ctx docs query --index`: rc 0 with `index complete: ` returns 0; rc 1 ending `: the corpus is empty` runs the old-place guard, returning 0 when no old-place repos or 1 naming the repos still at `docs/<repo>/<slug>.md`; any other answer prints `docs install: cannot read the corpus index` with the query's exit code and returns 2 | `ctx extension install docs-discipline` runs install with `CTX_EXTENSION_NAME=docs-discipline CTX_MODULE=docs` |
| `# hook: uninstall bin/docs lifecycle uninstall` | `CTX_ROOT=/Users/ahmetegesel/Projects/contexture CTX_EXTENSION_NAME=docs-discipline CTX_MODULE=docs` | Requires `CTX_ROOT` and exits 0; claims nothing about the corpus, which the uninstaller keeps or deletes on the human's answer | `ctx extension uninstall docs-discipline` runs uninstall with `CTX_EXTENSION_NAME=docs-discipline CTX_MODULE=docs` |

### After the wave

Rulings behind this binding: A35 part E consequence (accepted in the A35 ruling: "the docs
extension's nudge reads the scopes in hand as data and binds the new hook points"), A33 part 7
(the docs extension converts its corpus by its upgrade hook under the migration, after the wave's
version raises the data format), A33 part 7 rule 3 (the new docs version installs over a corpus
not yet converted), and A35 part A (the hook hands its record writes back, migrate lands them).
The human's ruling of 2026-12-25 (Sounds good, ruling the master's answer point SIX no longer
provisional) binds the nudge to `scope-in-hand` and `load-end`, and no longer to the conclusion,
so its reminder speaks as work begins, as it does at a task's start today; the master's
machine-form answer, provisional, keeps `--json` wherever today's verb has it (`get`, what
refers, and the lists of scopes and findings among them), so the nudge reads the scopes in hand
as JSON data through `ctx unit task list <unit> --status=progress --json` and parses no printed
text. The kept JSON read is the retained alias `ctx unit task list <unit> --status=progress
--json` under the one alias rule (A40; the old verb answers as the alias of the scope read);
the nudge parses no printed text. The docs extension's two rhythms are written as records of the
rhythm module's container keyed `docs-discipline/<name>` by the installer on install and update
and removed by its uninstall, untraced in this wave like the declarations it writes (A40 rhythms
ruling, point two; table 5 section 2.2 rule 1 and W9); no command writes an extension's or the
builtin's copy, and the installer's write or removal fires no hook point. The exact hook lines
beyond those points, the lifecycle subcommand names, the remaining scope selection and drop and
reopen binding and the version number remain Q5 and Q6; the upgrade hook's read path (Q7) and the install hook's format-1 behavior (Q8) are answered; Q8 is
answered by docs-containers NC18.

The hook lines in the docs module file become:

```
# hook: scope-in-hand bin/docs lifecycle scope-in-hand
# hook: load-end bin/docs lifecycle load-end
# hook: install bin/docs lifecycle install
# hook: uninstall bin/docs lifecycle uninstall
# hook: upgrade bin/docs lifecycle upgrade
# data-format: 2
# version: 1.16.1
```

The changed lines in the extension are:

| Line | Before | After | Why |
|---|---|---|---|
| module hook line | `# hook: task-landing bin/docs lifecycle task-landing` | replaced by `# hook: scope-in-hand bin/docs lifecycle scope-in-hand` | The `task-landing` point is gone (A35 part E); the human's ruling of 2026-12-25 (Sounds good, ruling the master's answer point SIX) binds the nudge to `scope-in-hand` and `load-end`, and no longer to the conclusion, with no `block` word (a voice and no veto) |
| upgrade line | absent | added `# hook: upgrade bin/docs lifecycle upgrade` | The wave raises `# data-format:`; migrate runs the upgrade hook only for a module whose declared data format is higher than its record's and only when the manifest carries `# hook: upgrade` (A33 part 7; `migrate.rs` `plan_formats`) |
| data format | `# data-format: 1` | `# data-format: 2` | The wave's docs version raises the number so migrate runs the upgrade hook (A35 part A; A33 part 7) |
| module file version | `# version: 1.15.1` (module line 2) | `# version: 1.16.1` | A payload change bumps the extension version; MINOR under the workspace version ceiling (named choice Q6) |
| manifest version | `# version: 1.15.1` (`extensions/docs-discipline/manifest` line 2) | `# version: 1.16.1` | The extension manifest version bumps with the payload (AGENTS.workspace.md extension versions; named choice Q6) |
| module description | `It nudges the unit's tasks at the unit module's task-landing and load-end points.` (module lines 29-30) | `It nudges the unit's scopes in hand at the unit module's scope-in-hand and load-end points.` | `task-landing` is gone, tasks become scopes (A35 part E), and the human's ruling of 2026-12-25 moves the nudge to `scope-in-hand` and `load-end`, reading scopes in hand as JSON data |
| manifest description | `unit task-landing and load-end nudges` and `the four lifecycle hooks` (manifest line 17) | `unit scope-in-hand and load-end nudges` and `the five hook lines` | The description names the removed `task-landing` point, the new binding, and the hook line count (A35 part E; human's ruling of 2026-12-25) |

| Hook line after | Handed, with one example | What it does after | Pinned example |
|---|---|---|---|
| `# hook: scope-in-hand bin/docs lifecycle scope-in-hand` | `CTX_HOOK_POINT=scope-in-hand CTX_UNIT=piano-at-forty CTX_SCOPE=left-hand` | `bin/docs lifecycle scope-in-hand` calls the nudge for that unit, speaking as work begins; the line carries no `block` word (a voice and no veto, the human's ruling of 2026-12-25), and the hook fires after the write has landed on a scope begun in hand, turned to, or turned in hand by ctx itself; the nudge reads the unit's scopes in hand as JSON data through the kept JSON read `ctx unit task list <unit> --status=progress --json` (`--json` stays wherever today's verb has it, `get`, what refers, and the lists of scopes and findings among them) and parses no printed text; drop and reopen do not bind this hook, and whether `ctx docs nudge` gains a scope selection flag or nudges every scope in hand is Q5's remaining choice | `ctx unit scope turn-to piano-at-forty left-hand` runs `bin/docs lifecycle scope-in-hand`, which nudges with `CTX_SCOPE=left-hand` |
| `# hook: load-end bin/docs lifecycle load-end` | `CTX_HOOK_POINT=load-end CTX_UNIT=piano-at-forty CTX_LOAD_FORM=main CTX_LOAD_PAGE=2` | `bin/docs lifecycle load-end` calls `ctx docs nudge piano-at-forty`; the nudge reads the unit's scopes in hand as JSON data through the kept JSON read `ctx unit task list <unit> --status=progress --json` (the master's machine-form answer, provisional), finds the scope in hand, and prints one nudge block per scope in hand; no `ctx unit task list` text and no `@task` block parse | `ctx unit load piano-at-forty 2` on a two page format 2 workspace finds the in-hand scope `left-hand` as JSON data and prints its nudge |
| `# hook: install bin/docs lifecycle install` | `CTX_HOOK_POINT` absent, `CTX_ROOT=/Users/ahmetegesel/Projects/contexture CTX_EXTENSION_NAME=docs-discipline CTX_EXTENSION_VERSION=1.16.1 CTX_MODULE=docs CTX_MODULE_DIR=/Users/ahmetegesel/Projects/contexture/.contexture/extensions/modules/docs` | Requires `CTX_ROOT` (else rc 2), prints the readiness warning only when readiness is 3, asks the private doorway `_data root`, returns 0 when the driver answers no folder, and accepts an unconverted corpus: it reads the install record's data format behind its manifest's, writes one line saying `ctx migrate` is owed, and accepts the install without the `ctx docs query --index` rc 2 refusal (at format 1 that query is a docs command and refuses rc 1 naming `ctx migrate`); every docs command still refuses rc 1 naming `ctx migrate` until migration runs (A33 part 7 rule 3; docs-containers NC18, question 15; Q8 answered). On a converted corpus the index query and the old-place guard run as today; the old-place guard runs only on a converted corpus. Beside the hook the installer writes the extension's two rhythms as records of the rhythm module's container keyed `docs-discipline/<name>`, untraced like the declarations (A40 rhythms ruling, point two) | `ctx extension install docs-discipline` succeeds over a format 1 corpus, prints one line saying `ctx migrate` is owed, and the next docs command refuses rc 1 naming `ctx migrate` |
| `# hook: uninstall bin/docs lifecycle uninstall` | `CTX_HOOK_POINT` absent, `CTX_ROOT=/Users/ahmetegesel/Projects/contexture CTX_EXTENSION_NAME=docs-discipline CTX_EXTENSION_VERSION=1.16.1 CTX_MODULE=docs` | Requires `CTX_ROOT`, exits 0, claims nothing about the corpus; the core uninstaller keeps or deletes its records on the human's answer and asks the record count in its question. Beside the hook the installer removes the extension's two rhythm records, untraced like the declarations (A40 rhythms ruling, point two) | `ctx extension uninstall docs-discipline` runs uninstall with `CTX_EXTENSION_VERSION=1.16.1` and the keep or delete question counts records |
| `# hook: upgrade bin/docs lifecycle upgrade` | `CTX_HOOK_POINT=upgrade CTX_ROOT=/Users/ahmetegesel/Projects/contexture PWD=/Users/ahmetegesel/Projects/contexture CTX_BIN=/Users/ahmetegesel/.local/bin/ctx LC_ALL=C CTX_MODULE=docs CTX_MODULE_DIR=/Users/ahmetegesel/Projects/contexture/.contexture/extensions/modules/docs`; no `CTX_SCRATCH_ROOT`; no `CTX_EXTENSION_*`; after the wave no `CTX_STORAGE_MOVE` environment token exists at all (the pass is held as a value; today the token lives in migrate's environment while the freeze is held and is removed on a successful release before the hook) | `bin/docs lifecycle upgrade` converts the old corpus and hands back one list of record writes per doc on its output in the private door's wire form (table 3; docs-containers NC17; Q4); migrate holds the freeze pass as a value, lands those lists itself through the shared record door with the freeze token as a value, and stamps data format 2 only after they land; a nonzero hook or a refused landing stops migrate before the format switch and leaves the step unstamped and `record.format: 1`; a dry-run preview starts the hook in a scratch copy of `.contexture` with `CTX_MIGRATE_DRY_RUN=1`, relays the issues on stderr and writes nothing (MC7 2186bb8a); a doc that does not fit conversion now passes, lands as it stands, and is named with what is off and the post-migration docs command (RULED26 ruling one). A workspace at format 1 admits, beside `ctx migrate`, the extension verbs install, update, and list, the extension catalog verbs add, update, and list, the version, every help form (a bare listed module word printing its help included), and the private hook reads (`ctx _data root` under `CTX_HOOK_POINT=install`, and `root`, `get`, `list`, `scan`, `search` under `CTX_HOOK_POINT=upgrade` while the freeze is held), while every other command refuses with `ctx: this workspace is at record format 1; run ctx migrate to move it to format 2 first (ERR_INVALID_TRANSITION)` (step six lane 2 a1c52130; A35 part A); Q7 is answered: the hook reads the old corpus through those private reads under the held freeze and `CTX_MIGRATE_DRY_RUN=1` in preview | `ctx migrate` with docs record 1 and manifest 2 runs `bin/docs lifecycle upgrade` with `CTX_HOOK_POINT=upgrade` and lands the returned writes |

`bin/docs lifecycle` answers the subcommands `scope-in-hand`, `load-end`, `install`,
`uninstall`, `upgrade`, and `probe`; the old `task-landing` subcommand is gone with its point.
The nudge reads the unit's scopes in hand as JSON data through the kept JSON read
`ctx unit task list <unit> --status=progress --json` and parses no printed text; the old text
parse of `ctx unit task list` and `@task` blocks is gone.

## 5. Every row's ruling or named choice

- Ruling rows and master-answer rows: `scope-concluded`, `scope-dropped`, `scope-reopened`, and
  `close` exist by A35 part E as amended by the A40 two-words ruling and stand beside
  `scope-in-hand` as ruled by the human's ruling of 2026-12-25; `close` keeps today's point name
  for the unit's close (the master's reading, provisional; Q10), the act being `ctx unit close
  <unit> --outcome=...`;
  `scope-concluded` fires on a scope's conclusion only (a lane has no conclude under the A40 lane
  ruling), and a lane's report landing fires no hook point (provisional, Q9); `scope-in-hand`
  exists by the human's ruling of 2026-12-25 (Sounds good, ruling the master's answer point SIX no
  longer provisional, amending the A35 part E default), fired after the write has landed when a
  scope is begun in hand, turned to, or turned in hand by ctx itself because work landed in it, a
  voice and no veto like every point, with no block word, handing the unit and the scope; its
  name `scope-in-hand` is ruled (the human's ruling of 2026-12-25 and the A40 names-as-ruled
  list); the manifest parser refuses a `block` word on `scope-in-hand` at parse; `load-pre`,
  `load-post`, and `load-end` stay over the paged load with today's pairs by the master's answer
  point ONE, provisional (Q3 answered), and `load-end` stands beside `scope-in-hand` as ruled;
  `stamp` and `refresh` are gone by A35 part E and answer rc 0 by part F; the stamp is one field
  on the unit's record set by the `--rhythm` flag on any act that writes into the unit and on
  lane delegate and read by `ctx rhythm current`, ruled at A40 point four, and the `--rhythm`
  stamp flag fires no hook point; `task-landing` leaves in its place and `close` stays; lifecycle
  names stay as the rulings leave them; the installer writes and removes an extension's rhythm
  records untraced, ruled at A40 point two; the docs upgrade hook, data format 2, no pass token,
  and returned writes are ruled at A33 part 7 and A35 part A; the docs nudge binds `scope-in-hand`
  and `load-end` by the human's ruling of 2026-12-25, and its JSON data read (`ctx unit task list
  <unit> --status=progress --json`, the retained alias) by the master's machine-form answer,
  provisional. The other five points of the master's check and its smaller answers not taken back
  by the A40 rulings stay provisional as the master wrote them.
- Named-choice rows: the context pairs handed by `scope-in-hand`, `scope-concluded`,
  `scope-dropped`, and `scope-reopened` (Q1, Q2); the point name `close` and its pairs (Q1, Q2,
  Q10, the master's reading keeps today's name provisional); whether a lane's report landing
  fires a hook point (Q9, provisional none); the unit's `rhythm_stamp` field name and shape and
  the `--rhythm` flag's acts (the master's word leaves the field name to the build; the A40
  rhythms ruling names the flag); the upgrade hook's remaining context names and returned write
  wire as one list per doc in the private door's wire form (Q4, aligned with docs-containers
  NC17); the docs extension's hook lines beyond the bound points, its scope selection, and
  whether drop and reopen nudge (Q5); the docs version number 1.16.1 in both the module file and
  the manifest (Q6); the install
  hook's format-1 behavior (Q8, answered by docs-containers NC18); the extension copy keyed by
  the extension's name (`docs-discipline/<name>`, provisional).

## 6. Questions for the master: open ones with the dispatcher's provisional answer, and answers taken

### Q1. What context pairs do the new scope and unit points hand?

- Why no ruling settles the pairs: the point names are ruled. The human's ruling of 2026-12-25
  (Sounds good, ruling the master's answer point SIX no longer provisional) names `scope-in-hand`,
  its firing after the write has landed on all three ways a scope comes in hand, and its voice
  with no veto and no block word (section 3); the A40 names-as-ruled list (the master's word)
  names the hook points `scope-in-hand`, `scope-concluded`, `scope-dropped`, and `scope-reopened`;
  the A40 two-words ruling names the act `close`, and the master's reading keeps today's point
  name `close` for it (provisional; Q10). A35 part E and finding `UNIT_VERBS_AS_SETTLED` name the
  events "a scope concluded, dropped, or reopened" and "a unit's end" (now the unit's close, A40)
  and say the list is a public contract, but no ruling names the context pairs each scope point
  hands; the table chooses the pairs.
- Provisional answer: each of `scope-in-hand`, `scope-concluded`, `scope-dropped`, and
  `scope-reopened` hands `CTX_UNIT=<unit>` and `CTX_SCOPE=<scope slug>`; `close` hands
  `CTX_UNIT=<unit>` only, today's name kept (the master's reading, provisional; Q10). `CTX_ACT`
  and `CTX_SLUGS` leave with `task-landing`.
- Alternative named in the question: `CTX_SLUGS` kept in place of `CTX_SCOPE` on the scope
  points.
- Rows that move if the master answers otherwise: the point table, the pairs table, the context
  names table, and the docs binding in sections 3 and 4.

### Q2. Do the new scope and unit points hand anything beyond the identifiers (outcome, reason, criteria, part)?

- Why no ruling settles it: no ruling names any context pair for the new points; only the events
  are named. Per the human's ruling of 2026-12-25, `scope-in-hand` hands the unit and the scope
  only, after the write has landed; this question stays open for the other points, whose smaller
  answers stand as the master wrote them, provisional.
- Provisional answer: no. They hand the identifiers only (`CTX_UNIT`, and `CTX_SCOPE` for the
  scope points); the outcome, the reason, and the criteria stay in the record, and a hook that
  needs them reads the record by address through ctx. Loose before sophisticated, and today's
  `close` handed only `CTX_UNIT`.
- Rows that move if the master answers otherwise: the pairs table and the docs binding example
  values.

### Q3. Are the five hook points finding `UNIT_VERBS_AS_SETTLED` enumerates exhaustive, and do `load-pre` and `load-post` leave after the wave?

- Answered by the master's check (point ONE, 2026-12-25, provisional): no, the five points are
  what changes, not a closed list. The load keeps its pages as today,
  `ctx unit load <unit> [<page>]`, a page ending only where its budget ends, the new sections in
  the draft's order, a lane's load likewise; `load-end` fires after the last page with today's
  pairs (`CTX_UNIT`, `CTX_LOAD_FORM`,
  `CTX_LOAD_PAGE`); `load-pre` and `load-post` stay as today, with their firing points and pairs
  over the paged load. The answer rests on the human's verdicts of 2026-12-06 (finding
  `LOAD_RULES_AS_THE_HUMAN_SETTLED_THEM`): no whole form of the load, and pages filled to their
  budget (finding `RECORD_LOAD_AND_WINDOW_FLOOR` as amended by it). The master's own unit loads
  about 414,000 bytes, eleven pages today, which no harness prints from one command.
- Rows that moved to the master's answer: the after-wave point table, the pairs table, the context
  names table, the docs `load-end` row in section 4, and Q5's nudge read.

### Q4. What environment does the `upgrade` hook carry after the wave, and how does its returned write list cross the process boundary?

- Why no ruling settles it: A33 part 7 and A35 part A rule that no hook is told the freeze pass
  and no write is made by a child, and that the docs upgrade hook hands its record writes back
  for migrate to land; they do not name the hook's remaining environment lines or the wire shape
  of the returned list (the private door's wire is table 3). The read path of the old corpus
  under the format-1 gate is Q7, answered by step six's admission of the private hook reads.
- Today on main: migrate sets `CTX_STORAGE_MOVE` in its own process environment while the freeze
  is held (`Freeze::take`) and removes it when the freeze releases successfully (`Freeze::release`)
  before the extension-data-format step runs its upgrade hooks, so the normal upgrade hook does
  not inherit it; only a failed release leaves it in migrate's environment, or a caller exported
  it. `hooks.rs` `hook_env` does not remove it.
- Provisional answer: the name `upgrade` and its environment stay as today (`CTX_HOOK_POINT=upgrade`,
  `CTX_ROOT`, `PWD`, `CTX_BIN`, `LC_ALL=C`, `CTX_MODULE`, `CTX_MODULE_DIR`, no `CTX_SCRATCH_ROOT`,
  no `CTX_EXTENSION_*`); after the wave the freeze pass is a value handed to the shared logic for
  the migration's writes alone, so no `CTX_STORAGE_MOVE` environment token exists at all, and the
  hook holds no write authority. The hook writes one list of record writes per doc to stdout in
  the private door's wire form (table 3), handed back for migrate to land, and migrate captures
  stdout and lands each list through the shared record door (`data_door::migrate`) with the
  freeze token as a value, relaying stderr; the shared logic builds the driver's batch, and no
  write is made by a child. The one-list-per-doc grouping is docs-containers NC17 (question 14),
  aligned with CODE QUESTION 1's provisional; the ruling names only that the hook hands its
  writes back and migrate lands them. A nonzero hook or refused landing stops migrate before the
  format stamp and leaves `record.format: 1`. The dry-run preview starts the hook in a scratch
  copy of `.contexture` under `.contexture/tmp/migrate-preview-<pid>-<module>` with
  `CTX_MIGRATE_DRY_RUN=1`, relays its issues on stderr, and removes the copy (MC7 2186bb8a);
  step six holds the hook's library path under `CTX_HOOK_POINT=upgrade` and the held freeze.
- Rows that move if the master answers otherwise: the `upgrade` lifecycle row and the docs
  `upgrade` binding row.

### Q5. Which new hook points does the docs extension bind, and what does its nudge do on each?

- Answered in part by the human's ruling of 2026-12-25 (Sounds good, ruling the master's answer
  point SIX no longer provisional) and by the master's machine-form answer, provisional: the docs
  module binds `scope-in-hand` and `load-end`, and no longer the conclusion, so its reminder
  speaks as work begins; the nudge reads the unit's scopes in hand as JSON data, parsing no
  printed text, and `--json` stays wherever today's verb has it (`get`, what refers, and the lists
  of scopes and findings among them). The human's ruling replaces the dispatcher's provisional
  `scope-concluded` binding and the master's provisional point SIX.
- The kept JSON read the nudge calls is settled by the commands table (section 2.1 `ctx unit
  task list` row and question 17): `ctx unit task list <unit> --status=progress --json`, which answers the unit's
  scopes in hand as JSON data; that sub-question is closed.
- Still open: whether the nudge binds `scope-dropped` or `scope-reopened` (provisional: no; those
  acts do not put a scope in hand or conclude docs work), and the scope-selection spelling (the
  commands table lists `ctx docs nudge` as an unchanged surface with no `--scope` flag;
  provisional: the hook calls the nudge for the unit alone and the nudge nudges every scope in
  hand, or the commands table pins a selection spelling beside the unchanged surface; no
  `--scope` flag is invented here).
- Rows that move if the master answers otherwise: the docs binding hook lines and behavior rows
  in section 4, and the commands table's `ctx docs nudge` row and machine-form rows.

### Q6. What version does the docs extension take for the wave?

- Why no ruling settles it: the rulings require the docs extension to declare data format 1
  before the wave and raise it in the wave; the workspace version rules and the version ceiling
  govern the version number, and no ruling names the new version.
- Provisional answer: `# data-format: 2` is the ruled raise; `# version: 1.16.1` is a MINOR bump
  for the payload change (docs-discipline 1.15.1 to 1.16.1) in both the module file and the
  extension manifest, following the local version ceiling of MINOR at most, with what breaks
  named in the changelog. 1.16.1 is the natural answer, not a design choice requiring another
  number.
- Rows that move if the master answers otherwise: the docs changed-line table and the example
  version values in section 4.

### Q7. How does the docs upgrade hook read the old corpus under the format-1 gate?

- Answered by step six (lane 2 a1c52130; `base/crates/engine/src/ctx.rs#format_one_admits`):
  at format 1 only `ctx migrate`, `extension install`, `extension update <ext>`,
  `extension list`, `extension catalog add`, `extension catalog update`, `extension catalog list`,
  `--version`, every help form (a bare listed module word printing its help included), and the
  private reads are admitted, with
  `ctx _data root` admitted under `CTX_HOOK_POINT=install` and `ctx _data root|get|list|scan|search`
  admitted under `CTX_HOOK_POINT=upgrade` while the freeze is held; every other invocation
  refuses with `ctx: this workspace is at record format 1; run ctx migrate to move it to format 2
  first (ERR_INVALID_TRANSITION)`. A preview dry run sets `CTX_MIGRATE_DRY_RUN=1` in a scratch
  copy of `.contexture` under `.contexture/tmp/migrate-preview-<pid>-<module>`, relays the hook's
  stderr issues and removes the copy (MC7 2186bb8a).
- Rows that moved to the answer: the `upgrade` lifecycle row, the docs `upgrade` binding row in
  section 4, and Q4's answer.

### Q8. What does the docs install hook do at format 1 when the index query refuses?

- Answered by docs-containers NC18 (question 15; DOCSGROUND QUESTION 3): the new docs version's
  install hook reads the install record's data format behind its manifest's, writes one line
  saying `ctx migrate` is owed, and accepts the install without the `ctx docs query --index`
  rc 2 refusal (at format 1 that query is a docs command and refuses rc 1 naming `ctx migrate`);
  every docs command still refuses rc 1 naming `ctx migrate` until migration runs. The
  old-place guard runs only on a converted corpus; on a converted corpus the hook keeps today's
  index query and old-place guard. A33 part 7 rule 3 rules that the new docs version installs
  over a corpus not yet converted.
- Rows that moved to this answer: the docs `install` binding row in section 4, and the
  reference to Q8 in section 4 and section 5.

### Q9. Does a lane's report landing fire a hook point?

- Why no ruling settles it: the A40 lane ruling names the lane's landing as its return arriving on
  the parent's wait and shown as new until the parent acts, and names no hook point for it; the
  point list of finding `UNIT_VERBS_AS_SETTLED` enumerates the scope points and a unit's close and
  mentions no lane return, and the master's check's point SIX names only `scope-in-hand`.
- Provisional answer: no. A lane's report landing closes the parent's wait as arrived, naming
  where the report is read, and fires no hook point; the record shows the arrival as new until
  the parent acts, and no point name is invented for it. A scope's conclusion still fires
  `scope-concluded`, a lane having no conclude to fire it.
- Rows that move if the master answers otherwise: the point table, the pairs table, and the
  context names table in section 3.

### Q10. Does the hook point for a unit's close keep today's name `close` or take another?

- Why no ruling settles it: the A40 two-words ruling names the act `close` and the status active or
  closed, and the master's reading, provisional, is that the hook point for a unit's close keeps
  today's name `close`, the table's `unit-end` withdrawn; the human's ruling does not speak the
  point's spelling.
- Provisional answer: today's name `close` stays, handed with `CTX_UNIT=<unit>` only, fired after
  the close lands and its answer is printed (`ctx unit close <unit> --outcome=...`); a manifest
  line naming `unit-end` is refused at parse. `close` is no longer a removed today name and no
  replacement pair is added.
- Rows that move if the master answers otherwise: the point table, the pairs table, the context
  names table, and the examples of sections 3 and 4.

## 7. Sources read

- Rulings and findings: store detail `unified-ecosystem--build-the-record-as-pieces--20` whole;
  store detail `unified-ecosystem--settle-what-is-live-and-how-it-is-digested--23` whole; findings
  `unified-ecosystem` `RHYTHMS_AS_SETTLED`, `THREE_RUNG_AUTOMATION_LADDER`,
  `HOW_PIECES_AS_RECORDS_ARE_BUILT`, `CORRECTIONS_AS_SETTLED`,
  `SEPARATION_OF_CORE_AND_APPS_AS_SETTLED`, `UNIT_VERBS_AS_SETTLED`,
  `SCENARIOS_OF_THE_VERBS_PLAYED`, `LOAD_RULES_AS_THE_HUMAN_SETTLED_THEM`, and
  `RECORD_LOAD_AND_WINDOW_FLOOR`; finding one-wave-records-and-commands
  `WHAT_THE_CHECK_OF_THE_GROUND_HANDS_THIS_WAVE`; the master's check of the five tables,
  entry `2026-12-25-the-masters-check-of-the-five-tables-six-things-off-against-the-design`
  (points ONE to FIVE and the smaller answers, provisional; point SIX ruled by the human); the
  human's ruling entries
  `unit#unified-ecosystem/entry/2026-12-25-ruling-one-more-hook-point-a-scope-comes-in-hand-and-the-docs-reminder-binds-it`
  and
  `unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-word-the-hook-point-for-a-scope-coming-in-hand-is-ruled-by-the-human`;
  the master's word of 2026-12-25, entry
  `unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-word-the-names-are-ruled-rhythms-the-acts-that-correct-the-lane-and-two-words`,
  and the A40 rulings it names:
  `unit#unified-ecosystem/entry/2026-12-25-ruling-rhythms-are-records-the-twin-of-todays-with-two-new-commands`,
  `unit#unified-ecosystem/entry/2026-12-25-ruling-each-kind-has-its-own-update-and-nothing-in-a-unit-is-removed-or-looked-at`,
  `unit#unified-ecosystem/entry/2026-12-25-ruling-the-lane-is-the-twin-of-todays-a-brief-a-journal-and-a-report-with-three-commands`,
  and
  `unit#unified-ecosystem/entry/2026-12-25-ruling-a-unit-is-closed-as-today-and-entry-and-journal-are-the-stored-words-the-names-walked`;
  finding `UNIT_VERBS_AS_SETTLED` as amended at A39; lane reports
  `unified-ecosystem/lane/ground-the-one-wave-against-the-code-on-main/report`,
  `unified-ecosystem/lane/ground-the-one-wave-against-the-neighbours-and-the-future-plans/report`,
  and `unified-ecosystem/lane/replay-the-scenarios-on-the-draft-of-a35/report` (the hook mentions
  checked; the replay has none); the rework blueprint reports
  `one-wave-records-and-commands/lane/rework-blueprint-rhythm-names/report` and
  `one-wave-records-and-commands/lane/rework-blueprint-correct-lane/report`; and the hooks
  table's own review, harden, and master-answer reports.
- Code on main `8dc45b2c`: `base/crates/engine/src/hooks.rs`;
  `base/crates/engine/src/discovery.rs` at `hook`; `base/crates/ctx-core/src/contract.rs` at
  `HookTell`, `HookPoint`, `Plan`, `HookOutcome`, and `Landing`;
  `base/crates/ctx-loop/src/hooks.rs`; `base/crates/engine/src/program.rs` at `lifecycle` and
  `run_sink`; `base/crates/engine/src/unit_verbs/task.rs`, `close.rs`, `load.rs`, `stamp.rs`,
  `refresh.rs`; `base/crates/ctx-core/src/tasks.rs`; `base/crates/ctx-core/src/sessions.rs`;
  `base/crates/engine/src/package/install.rs` and `uninstall.rs` at `hook_env` and the lifecycle
  calls; `base/crates/engine/src/package/driver.rs` at the driver hook setup;
  `base/crates/engine/src/migrate.rs` at `plan_formats`, `Freeze`, `Step::ExtensionFormats`, and
  `extension_formats`; the commands table `one-wave/tables/commands.md` at the load, get, docs
  nudge, scope reopen, unit close, and today-verb rows and questions 17 and 36; the rhythm
  container and the unit's stamp field in table 1 section 2.11 and section 2.1, the rhythm
  module's five commands in table 2 section 1.4, and the docs extension's rhythm records in
  table 5 section 2.2 rule 1 and W9; and
  `extensions/docs-discipline/.contexture/extensions/modules/docs/module`,
  `extensions/docs-discipline/manifest`,
  `extensions/docs-discipline/rust/crates/docs/src/lifecycle.rs`, and
  `extensions/docs-discipline/rust/crates/docs/src/nudge.rs`.

No em dash and no spaced hyphen appears in this file; hyphens appear only inside compound words,
code identifiers, paths, and markdown table separators.
