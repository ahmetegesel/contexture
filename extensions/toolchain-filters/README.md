# toolchain-filters: test runner and compiler filters

The toolchain-filters extension packages ecosystem-specific output filters for common test runners and compilers.

Contexture's core ships with low-risk filters for Git unified diffs (`diff`), directory listings (`list`), and generic logs (`log`), built into the binary and answered in process. This extension adds a menu of modular filters for developer toolchains, without adding external dependencies or maintenance burden to Contexture core. One Rust binary carries all five filters, selected by a mode argument; the installer copies the matching prebuilt binary for the host platform.

## Investigate Before Adopting

This extension is a menu, not a bundle. A filter earns its place only when the workspace actually emits the stream it matches, so inventory first:

1. List the commands the workspace really runs: package scripts, CI jobs, Makefiles, and the rhythms or docs that name test and build commands.
2. Match each command group against the menu below, by the streams it emits and the stack it serves.
3. Adopt only the matching subset. A filter for a stream the workspace never emits is dead weight: it joins every discovery scan and claims a command identity in every runner selection.

The investigation that produced this menu is the worked example: a multi-project workspace of Astro, Nuxt, React Router, GraphQL, and Flutter projects kept the core filters plus `pytest`, adapted `vitest` and `compiler-errors` to its real stream shapes, and marked `cargo-test` and `go-test` for retirement because no Rust or Go code existed there, a workspace-local act rather than a base change. The menu keeps all five filters; the adopted subset is each workspace's own verdict.

## How Discovery Works

`ctx run` answers the builtin filters (`diff`, `list`, `log`) first, in process; then it reads every module's `# filter: <name> <program>` lines and each filter's `filter-rules/<name>` file, the other modules by name. A module that declares no filter line contributes no filter. This extension declares five lines that run one binary with a mode apiece (`bin/toolchain-filter cargo-test`, and so on), installed inside its module folder.

- Runner mode (`ctx run <cmd>`) selects by command identity: the `command: <regex>` line of the filter's rules file is matched against the reconstructed command line (the basename of the command plus its arguments). First match wins, and two filters claiming one command raise a filter clash warning naming both and `run.filter-prefer`.
- Stdin mode (`<cmd> | ctx run`) selects by stream signature: the `match: <regex>` line of the rules file is tested against a sample of the first 40 lines. The builtin `log` filter is the fallback.
- A stream holding a NUL byte in its first 8000 bytes is binary and passes through byte for byte, before the ANSI strip and selection, so no filter sees it, an explicit `--filter` included.
- ANSI escape sequences are stripped from text before selection and filtering, so colored output matches its plain shapes; the captured bytes stay untouched for the fail-safe comparison and every exact copy.
- Guards: empty or grown output falls back to the exact copy of the command's stdout (the joined stdout and stderr text under a `stream: merged` filter); a shrinking filter with no notice line falls back to the exact copy unless its rules file declares `format-only:`; a filter output identical to the captured stdout hands back the exact bytes too; a notice-only output passes through so a false-green signal is never hidden; command stderr stays visible, whole on failure or empty stdout and tail-capped with its own notice otherwise.
- `COMPACT_DISABLE=1` bypasses compaction and passes the stream through byte for byte; `COMPACT_DEBUG=1` reports the selection, the filter name and the match line, on stderr.

```sh
cargo test | ctx run
pytest | ctx run
npx vitest run | ctx run
go test ./... | ctx run
```

When no specialized filter matches, `ctx run` falls back to the builtin `log` filter or passes the command's exact output through unaltered.

## The Filter Menu

| Filter | Matches | Commands claimed | Served stack | Behavior |
|---|---|---|---|---|
| `cargo-test` | `^running [0-9]+ test` | `cargo test` | Rust | Collapses passing tests into numeric counts; isolates failed tests and assertion traces. |
| `compiler-errors` | tsc terse `file(12,5): error TS2322:` and tsc pretty `file:12:5` heads, plus gcc and clang `file:12:5: error:` and the rustc `error[E0308]:` form | `tsc`, `gcc`, `clang` | TypeScript, C, C++, Rust | Caps diagnostic cascades at 20 errors with an elision notice; a non-zero exit with no parsed diagnostic emits a false-green notice alone. |
| `go-test` | `^=== RUN` | `go test` | Go | Collapses `--- PASS` lines; preserves `--- FAIL` traces and package status. |
| `pytest` | `^=+ test session starts =+` or `collected [0-9]+ item` | `pytest`, `python -m pytest`, `python3 -m pytest` | Python | Collapses passed tests and quiet progress lines; isolates failures, XPASS, and XFAIL; keeps the final counters. |
| `vitest` | vitest and jest markers (`✓`, `❯`, `×`, `↓`, `PASS`, `FAIL`, `Test Files`, `Tests`) | `vitest`, `jest`, `npx vitest`, `npx jest` | JavaScript, TypeScript | Collapses passing suites and specs; isolates failing suites and cases with their details verbatim. |

Each filter's `filter-rules/<name>` file carries the exact `match:` and `command:` regexes; the table states what they target.

## Adoption

Install the pack into the extension root, on the human's go at the act:

```sh
ctx extension install toolchain-filters
```

The install lands the module at
`.contexture/extensions/modules/toolchain-filters/` with its module manifest,
its `bin/toolchain-filter` program, and its `filter-rules/` selection files,
where `ctx run` discovers the declarations. The installed module is
workspace-owned: remove the filter lines the inventory did not match, because
each one joins the discovery scan and can claim a command identity. To adopt a
single filter without the pack, copy the program and its rules into a
workspace module and declare the one filter line there:

```sh
mkdir -p .contexture/modules/my-filters/bin .contexture/modules/my-filters/filter-rules
cp .contexture/extensions/modules/toolchain-filters/bin/toolchain-filter .contexture/modules/my-filters/bin/
cp .contexture/extensions/modules/toolchain-filters/filter-rules/vitest .contexture/modules/my-filters/filter-rules/
printf '# filter: vitest bin/toolchain-filter vitest\n' > .contexture/modules/my-filters/module
chmod +x .contexture/modules/my-filters/bin/toolchain-filter
```

The filters' test material stays upstream, under `extensions/toolchain-filters/tests/`: the upstream harness pins the extension's filters, and an adopted copy runs the same binary, so the pairs pin it too. A workspace carries no test material: the `tests/` folder lives with the extension, is never copied, and the upstream runner may invoke it.

## Tests

Every filter carries input and expected-output pairs upstream, in a `tests/` folder (its README carries the why, the roots, and the maintenance contract):

```text
tests/filters/pairs/                     the core filters
extensions/toolchain-filters/tests/       the extension filters
```

A pair is named `<filter>-<case>.in` and `<filter>-<case>.expected`. Run the tests from the repository's `tests/` folder:

```sh
bun run test:filters
bun run test:toolchain-filters
```

The extension's own harness builds the crate (`cargo test --manifest-path extensions/toolchain-filters/rust/Cargo.toml`) and every case pipes an input through the built binary with the same environment the engine gives a filter. The vitest project stages the extension's own module tree and the built host binary into the sandbox's extension root, its installed layout, and pipes each input through the runner (`ctx run --filter=<filter>`), byte-comparing the output with the expected file and failing at the first differing offset. The presence check fails when a filter carries no fixture pair, so a new filter is not done until it has one. Mechanics cases pin the runner itself: the ANSI strip, command identity in runner mode, and the notice-only false-green output.

## Writing Custom Filters

A filter is any declared program that reads the captured output on stdin, sees the command's exit code in `COMPACT_EXIT`, and writes the shortened output on stdout. This pack's five filters are modes of the one Rust binary; a new mode is one function in the crate plus a fixture pair.

1. Add the mode to `rust/src/main.rs` and its name to `MODES`.
2. Create `.contexture/extensions/modules/toolchain-filters/filter-rules/<your-tool>`.
3. Add `match: <regex>` for the stdin signature and `command: <regex>` for runner identity to the rules file, and declare the filter in the module manifest: `# filter: <your-tool> bin/toolchain-filter <your-tool>`.
4. Add the optional rules: `stream: merged` (merge the command's stderr into the filtered stream, for compiler-style tools whose diagnostics land on stderr), `format-only: <why>` (declare marker-less reductions as layout, not lost content).
5. Keep the fail-safe fallback: if output would be empty or larger than the input, print the input lines unchanged; the engine treats an output identical to the captured stdout like an empty or grown one and hands back the exact copy.
6. Emit a notice when truncating: a marker line carrying one of `collapsed`, `elided`, `repeated`, `capped`, or a `COMPACT_DISABLE` recovery pointer; a shrink with no notice falls back to raw.
7. Add a fixture pair under the extension's `tests/` folder and run both test commands.

### Rules File Gotchas

- **One key per line.** The runner reads the rules as a declaration; a repeated key refuses, and a directive stays on one line.
- **Regexes travel verbatim.** The runner matches the `command:` and `match:` lines itself, so keep backslash escapes (`\(`, `\[`) exactly as the regex needs them.
- **Selection is the contract.** A broad `command:` claims a command identity for every run in the workspace; keep it as exact as the tool's invocations.

## Needs

None beyond the base: a released copy carries one prebuilt Rust binary per released platform, and the installer copies the matching one; a source folder built here holds only the triples built here, so build the host file into `rust/dist/<triple>` first (rust/README) when installing from a checkout. Building the crate needs cargo; an adopter does not. The filters receive the command's stream, not its toolchain.

## Contributing

A new filter or an adapted one lands upstream with its fixture pair (the presence check fails without one) and a green run of `bun run test:filters` and `bun run test:toolchain-filters`. Keep each filter's `match:` and `command:` rules exact: they are the selection contract. Packaging, naming, and the test convention are in `docs/extensions.md`.
