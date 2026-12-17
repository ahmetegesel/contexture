# tests/ledger: the outside-case ledger

One tracked TSV file per family, `tests/ledger/<family>.tsv`, lists every outside case that
drives one of the family's verbs, by file and full title as a vitest JSON report names the case.
The ledger is checked against a named vitest JSON report by `tests/support/check-ledger.ts`.

## The family files and their order

The eight family ledgers are read in this order at the unit's separation build order. The order
is recorded here so a sorting lane and the family tasks read the same sequence; a later measured
dependency may swap two only when the swap is named with its reason.

1. `tests/ledger/task-verbs.tsv`: the task verbs, first as the master's sorted pattern
2. `tests/ledger/unit-writing-verbs.tsv`: the unit's writing verbs, bootstrap, stamp, objective, close, reopen, refs
3. `tests/ledger/entries-and-findings.tsv`: the journal's and the knowledge's verbs
4. `tests/ledger/reading-verbs.tsv`: the unit's reading verbs
5. `tests/ledger/transfer-and-sweeps.tsv`: transfer and the two sweep verbs
6. `tests/ledger/lanes-and-rhythms.tsv`: the lane verbs and the rhythm verbs
7. `tests/ledger/store-verbs-and-configuration.tsv`: the store verbs and the configuration verbs
8. `tests/ledger/reference-check-and-turns.tsv`: the reference check and the turns, last after its unix loop stand-ins are replaced; a family leaning on a loop test first has its stand-in replaced so the test runs on every platform

## The columns

The header row is exact, tab-separated:

```
family	file	full_title	kind	door	disposition	owner_family	staying_tests	plants
```

- `family`: the family id, equal to the ledger file's stem.
- `file`: the test file's path from the repository root (`tests/...` or `extensions/...`).
- `full_title`: the case's full title as the vitest JSON reporter names it (`assertionResult.fullName`, the ancestor titles and title joined as the reporter emits them).
- `kind`: one of the six kinds: `logic`, `door`, `command-line-own` (the command line's own), `process`, `setup`, `shared`. `shared` means logic shared by every family; `setup` means a verb used only to prepare another subject. A mixed case is split per assertion into rows that share `file` and `full_title`.
- `door`: `command-line`, `data-program`, `other`, or `private`.
- `disposition`: `kept` or `retired`. Only `logic` and `door` rows retire; a case of the command line's own, of a process, of setup, or shared is kept untouched.
- `owner_family`: on a non-shared row, `-`. On a `shared` row, the family that owns its logic, one of the eight family slugs: `task-verbs`, `unit-writing-verbs`, `entries-and-findings`, `reading-verbs`, `transfer-and-sweeps`, `lanes-and-rhythms`, `store-verbs-and-configuration`, `reference-check-and-turns`. A shared row is sorted into that family's ledger, as logic, a door's proof, or the command line's own, when that family is taken; until then it is untouched.
- `staying_tests`: for a retired row, the staying test of each layer the row crosses, separated by `||`: `vitest:<file>::<full_title>` (a test present and passed in the report) or `rust:<path>::<fn name>` (a test declared in that source file). A retired `data-program` door row names at least one `rust:` entry, the record crate's in-process door wiring test. A kept row writes `-`.
- `plants`: for a retired row, its plants separated by `||` (the plant's diff or scratch kept by the retiring lane). A kept row writes `-`.

Every field escapes backslash, tab, newline, and carriage return as `\\`, `\t`, `\n`, and `\r`.
Rows sort by `file`, then `full_title`, ties broken by `kind`, `door`, and `disposition`.
A mixed case whose rows include a kept row must be present and passed in the report; only a case
whose rows are all retired must be absent.

## The two doors

The command line keeps one outside case for each verb, the cheapest that crosses that verb's own
wiring and shows its answer on the streams and its exit code. The data program's door keeps no
outside case for each verb, only a few for the door as a whole: that the program starts, answers
on its wire, exits right, and holds its two own rules, a caller's full address landing unchecked
and no hook told. Each verb's wiring at that door, the job built from the wire call and the
answer put back on the wire, is held by an in-process test of the record crate on every platform.
A verb whose wiring cannot be reached in process without a change of the product keeps its one
outside case there, marked `door=data-program`, `disposition=kept`, and names the fallback reason
in `plants` prefixed `fallback:`.

Before a retired row goes, the retire rule plants a break at each layer it crosses: the outside
case reads red on the plant first, then the named staying test reads red, then both read green
once the source is restored. A retired data-program door row also carries the in-process record
crate wiring test and its plant; a break in that verb's door wiring reads red on the outside case
first and then red on the in-process test.

## The checker

```
bun tests/support/check-ledger.ts <report.json> <ledger.tsv> [--complete]
```

The checker reads a named vitest JSON report (`tests/.reports/last.json` is the run's report)
and one ledger file. It exits 0 only when the ledger's header, escapes, kinds, doors,
dispositions, owner families, and order are valid, every kept case is present and passed in the report, every
case whose rows are all retired is absent from the report, and every staying test is present and
passed (vitest entries) or declared (rust entries). With `--complete`, every test the report
carries must be named by a ledger row, so a row deleted from a clean ledger reads red. Exit 1
names each finding on stderr; exit 2 is a usage, read, or parse failure.

## The fixtures

`tests/ledger/fixtures/` holds the checker's clean fixture: `report.json`, `task-verbs.tsv`, and
`demo.rs`. `tests/governance/check-ledger.test.ts` reads them green, plants a deleted row from
the clean ledger and reads it red, and proves the other refusal readings.
