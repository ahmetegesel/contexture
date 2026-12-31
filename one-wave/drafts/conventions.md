@doc conventions conventions
  repo: workspace
  description: "Workspace conventions: git, line endings, releases, security, typography, the guide sync, and the Rust standard summary (the Rust API Guidelines, Clippy, SOLID and package by feature, OWASP and CWE, clig.dev, Diataxis, SemVer, Google review); the shipped extensions are outside this standard; an aspirational rule is the refactor debt, and the docs discipline rides the docs module laws and rhythms"
  sources: [AGENTS.workspace.md, AGENTS.local.md, docs/adoption.md, .gitattributes, .gitignore]
  keywords: [conventions, git, releases, secrets, laws]

@rule git/conventional-commits
  directive: must
  statement: "Use Conventional Commits (type(scope): description) for every commit message."
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "All workspace and repository commit messages."
  evidence: "git log --oneline"
  anti: "updated files and fixed bug"
  good: "fix(auth): handle expired token in refresh flow"

@rule git/commit-per-repo
  directive: must
  statement: "Stage and commit changes per repository independently; never mix multiple repositories in one commit."
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "All git commits across the workspace and its repositories."
  evidence: "git status -sb"
  anti: "git add . at the workspace root followed by one commit spanning several repositories"
  good: "git -C projects/<repo> commit -m 'feat(api): add orders endpoint'"

@rule git/line-endings
  directive: must
  statement: "Keep text LF on every machine through git attributes, never through each machine's settings: this repository's root attributes hold one line setting text=auto eol=lf for every tracked file, text=auto and never a forced text, so git still tells a binary by its content and keeps its bytes; ctx init seeds the marked eight-line LF block once, last in the workspace's root attributes (git takes each attribute from the last matching line), in the file's own line ending, and ctx migrate seeds the same block once through the one shared function on a format 0 drawer; an absent file is created with it, a file holding the whole block keeps every other byte, a half block refuses naming .gitattributes before any write, and a CRLF file gets the block appended in CRLF; a pre-v0.90.0 drawer, or a workspace whose attributes predate or dropped the block, takes it by hand, and a deny by default workspace whitelists its attributes file; a covered file the index already holds with CRLF is renormalized scoped to the covered files (git add --renormalize over the listed paths, git 2.26 or later), never by an unscoped renormalize; the native ctx reads either ending alike and writes LF, covering a file converted before the setting; the engine and the storage core read every file kind alike in LF and CRLF and write LF (the-engine-r-m2xwe)."
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "This repository's tracked files, and every workspace's drawer, loader, and overlays."
  caution: "A checkout under core.autocrlf=true (the usual Git for Windows setting) turns the drawer's text, the loader, and the overlays into CRLF wherever no attribute holds them LF."
  evidence: ".gitattributes text=auto eol=lf, engine::init::seed_lf"
  anti: "A forced text attribute that rewrites a binary value, or an unscoped git add --renormalize . that restages every CRLF file of the workspace's own"
  good: "One root line '* text=auto eol=lf' here, and the marked LF block placed last in a workspace's root attributes"

@rule security/never-commit-secrets
  directive: never
  statement: "Never commit plaintext secrets, connection strings, passwords, or API tokens into source control."
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "All repositories and configuration files."
  evidence: ".gitignore"
  caution: "Accidental credential leakage compromises staging and production infrastructure."
  anti: "connectionString = 'Server=db.internal;Password=secret123;'"
  good: "connectionString = builder.Configuration.GetConnectionString('Default')"

@rule typography/plain-hyphens
  directive: must
  statement: "Use plain ASCII hyphens only, and never as punctuation: no em dashes, en dashes, or spaced hyphens; commas, colons, periods, or parentheses instead, with hyphens inside compound words only."
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "All markdown, json, code comments, and commit messages."
  evidence: "AGENTS.local.md @laws dashes"
  anti: "Text that joins clauses with an em dash or a spaced hyphen"
  good: "Text that uses plain hyphens only, inside compound words"

@rule git/versioning
  directive: must
  statement: "Version semantics are contractual: MAJOR breaks existing artifacts (fields removed, shapes changed), MINOR adds sections or features, PATCH fixes wording; the agent applies PATCH and MINOR at ship, a MAJOR bump takes a human verdict. An extension's package version follows the same rule: a release that changes an extension's payload bumps that extension's version (AGENTS.workspace.md @git plugin versions)."
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "Releases of the convention and its payload."
  evidence: "AGENTS.workspace.md @git version"
  anti: "Renaming a field inside a PATCH release"
  good: "New module shipped as MINOR; wording fix as PATCH"

@rule git/ship-breath
  directive: must
  statement: "A release is a tag on what was merged and no code change; its work is one branch and one pull request that carries the version (base/Cargo.toml's version equal to the tag's, which the release workflow checks, with base/Cargo.lock as the build rewrites it, the loader's and the core law source's headers, and the laws golden, the governance workflows census reading them), the catalog's three archive lines naming the tag, and the CHANGELOG.md section, in which every commit of the tag range appears; on that branch audit onboarding and installation (base/.contexture/ONBOARDING.md, install.sh, and docs/adoption.md) alongside docs-sync, build ctx from the tree (bun run build:native from tests/), and run green once (bun run test:prerelease from tests/); the pull request's hosted rows for Linux and Windows are read once on a head that holds main; then the merge, after which no pipeline runs; then the annotated tag vX.Y.Z on the merge commit and the annotated vX.Y.Z-windows tag with it (vX.Y.Z-windows.N for a rebuild); the tags start the release workflow (.github/workflows/release.yml), which only releases: it builds each platform's program, starts each built program once, and publishes the main GitHub Release once every archive and SHA256SUMS are attached to its draft, after the publish checks that the catalog's three archive lines name the tag (a failed run's draft is deleted before a rerun), and the five Windows files as their own Release with --latest=false and its own sums; a gate run on another tree than the one released is not the gate"
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "Every release tag in the source repository."
  evidence: "AGENTS.workspace.md @git ship breath"
  caution: "A tag without its CHANGELOG section leaves the range unreadable to adopters."
  anti: "Tagging a release before its docs sync or CHANGELOG section land, or with a red release gate"
  good: "A green run, docs sync, and CHANGELOG section in the same breath as commit, push, and annotated tag"

@rule docs/docs-sync
  directive: must
  statement: "Every change to base mechanics, builtins, extensions, scripts, templates, or governance audits and updates README.md, relevant docs/ pages, onboarding guidance, the machine installer, and ctx init, the fresh-workspace writer, before ship; no release ships without documentation, onboarding, and installation checks updated in the same breath."
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "All changes to the engine, storage core, modules, templates, and governance material."
  evidence: "AGENTS.workspace.md @laws docs-sync"
  anti: "Shipping a module contract change with README.md and docs/modules.md untouched"
  good: "Path sweeps, README tables, docs pages, onboarding guidance, the machine installer, and ctx init checks updated before shipping"

@rule rust/format
  directive: must
  statement: "The Rust Style Guide and rustfmt: every Rust change lands formatted by rustfmt with its default configuration; no rustfmt.toml and no personal layout is added. (rust/f1)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every change under base/crates."
  evidence: "cargo fmt --all --check"

@rule rust/lints
  directive: must
  statement: "The Clippy lint groups: lint levels live in base/Cargo.toml under [workspace.lints] with base/clippy.toml beside it; a suppression is an #[expect] with a written reason, never an #[allow], and #[allow] appears only in generated code; a gate that cannot run is named as missing, never counted green. (rust/r2, rust/r3, rust/r4)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every crate and every suppression."
  evidence: "base/Cargo.toml [workspace.lints], base/clippy.toml"

@rule rust/deps
  directive: must
  statement: "The crates stay std only, with the one target-gated windows-sys dependency and no build dependency; rust-version 1.93 and edition 2021 hold for the release series, and a new dependency needs a measured need with the reason recorded. (rust/n9, rust/n7, rust/n8)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: ratified
  scope: "Every crate manifest and the workspace manifest."
  evidence: "base/Cargo.toml [workspace.dependencies]"

@rule rust/seams
  directive: must
  statement: "The Rust API Guidelines (C-CONV and C-GENERIC): use concrete borrowed types at the internal seams; an impl AsRef parameter appears only where a seam takes more than one reference form, with the reason recorded, and no broad impl Into is added. (rust/a16, rust/a29)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: ratified
  scope: "Every seam inside and across the crates."
  evidence: "engine::compose::refuse, storage::keyrule::admits"

@rule rust/panics
  directive: must
  statement: "The no-panic rule (the Rust API Guidelines and the Rustonomicon): production code has no reachable unwrap, expect, panic!, unreachable!, todo!, unimplemented!, unchecked indexing, or arithmetic on input-derived data; Result carries the failure, and test code may panic freely. (rust/p1, rust/p11)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every Rust function outside #[cfg(test)]."
  evidence: "clippy::unwrap_used"

@rule rust/errors
  directive: must
  statement: "The Rust API Guidelines failure guidance: each crate boundary exposes one situation-specific error carrier holding the exit code and the message bytes, with Display writing the exact contract bytes and implementing std::error::Error; no bare i32 or tuple crosses the boundary. (struct/error-carrier)"
  status: aspirational
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every crate boundary in base/crates."
  evidence: "engine::views::Refusal"

@rule rust/refusals
  directive: must
  statement: "A refusal is built by one constructor per crate and printed by one helper per layer, naming the code, the message and the values on one stderr line; a new refuse, fail, err, status_rc or say helper is a finding. (struct/error-construction, struct/refusal-helper)"
  status: aspirational
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every refusal and every verb that prints one."
  evidence: "engine::views::Refusal, engine::package::Stop"

@rule rust/unsafe
  directive: must
  statement: "The Rustonomicon Safety discipline: every unsafe block carries a SAFETY comment naming the invariant that makes it sound, every unsafe fn a Safety section, and unsafe stays in the smallest module that can uphold the invariant, behind a safe function. (rust/u2, rust/u3)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every unsafe block and unsafe function."
  evidence: "clippy::undocumented_unsafe_blocks"

@rule rust/type-surface
  directive: must
  statement: "Information hiding (Parnas) and ports and adapters: a type crossing a crate boundary exposes one opaque surface, or its fields are private or pub(crate); a sibling crate never builds it by struct literal. (struct/type-surface)"
  status: aspirational
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every type a sibling crate names."
  evidence: "record::store::Fail"

@rule rust/module-graph
  directive: must
  statement: "The Acyclic Dependencies Principle: a top module must not import, directly or through a cycle, another top module that imports it; shared types and readers move to a leaf both call down to. (struct/module-graph)"
  status: aspirational
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every top module in the four crates."
  evidence: "engine::discovery"

@rule rust/responsibility
  directive: must
  statement: "Separation of concerns and package by feature: a module is named for the responsibility it holds; a file serving more than one responsibility splits into modules named for the responsibility, never numbered parts. (struct/responsibility-name, rust/s1)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every module and every file split."
  evidence: "engine::views"

@rule rust/size
  directive: must
  statement: "Separation of concerns with size as a signal: a file over 800 lines or a function over 200 lines (100 at review) is a signal, not a gate: it states its reason or split plan in the crate root, and the split is judged by responsibility, call graph, type surface and tests. (struct/file-size-budget, struct/function-size-budget)"
  status: aspirational
  prevalence: universal
  layer: repo
  provenance: ratified
  scope: "Every production file and function."
  evidence: "base/crates/engine/src/package/install.rs"

@rule rust/docs
  directive: must
  statement: "Docs as code and the Rust API Guidelines: every cross-crate public item carries a doc line for the contract the signature cannot state; Errors, Panics and Safety sections appear only where they apply, and internals are documented at the module and crate headers. (rust/d8, struct/cross-crate-docs)"
  status: aspirational
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every cross-crate public item and every crate root."
  evidence: "base/crates/record/src/lib.rs"

@rule rust/tests
  directive: must
  statement: "Logic is proven once, where it lives, and the outside cases prove the doors: a piece of logic is proven by a test that reaches it directly, once, and never again through each verb, each write path, or each driver; an outside case, which drives the built ctx as a child, proves what only a door can show, that the door reaches its logic and what it prints, lands, and exits with; where two drivers are needed, what is proven is the switch between them, never the same logic run under each. (practice/test-split)"
  status: aspirational
  prevalence: universal
  layer: repo
  provenance: ratified
  scope: "Every test added, changed, or kept."
  caution: "The suite does not follow this yet: many cases still prove logic through the started program."
  evidence: "tests/README.md"

@rule rust/fix-with-test
  directive: must
  statement: "A bug fix lands with the test that would have caught it, and that test reads red before the fix and green after; the report names the plant and both readings. (rust/t6)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every bug fix."
  evidence: "tests/"

@rule rust/children
  directive: must
  statement: "Every child that can block or outlive its caller runs through the one bounded path, with a process group or job, a note while it runs and a bound; every spawn starts in the entry state of the caller through entry::child. (struct/child-discipline, struct/child-inheritance)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every child process a verb starts."
  evidence: "children::bounded, entry::child"

@rule cli/grammar
  directive: must
  statement: "The Command Line Interface Guidelines (clig.dev): a command names its verb first, then its operands, then its flags; a value-taking option takes a separate argument or an = form, flags without a value may group, and -- ends the parsing of the verb so the flags of a wrapped command pass through. (general/cli-option-syntax)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every verb and its help."
  evidence: "engine::ctx::main"

@rule cli/streams
  directive: must
  statement: "The answer goes to standard output; diagnostics, logs and errors go to standard error, so a pipeline never consumes a message as data. (general/cli-output-streams)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every verb answer and every diagnostic."
  evidence: "engine::ctx::main"

@rule cli/refusal
  directive: must
  statement: "A refusal names what failed, why and the next command or flag, one line where the contract says one line, with the stable code. (general/cli-error-text)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every refusal and every help text."
  evidence: "engine::package::Stop"

@rule cli/exit
  directive: must
  statement: "Return 0 on success, 1 on a semantic refusal, 2 on a storage or driver failure; never encode an error count; ctx run preserves the status of the wrapped command. (general/cli-exit-status)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every verb and ctx run."
  evidence: "engine::ctx::main"

@rule cli/disclosure
  directive: must
  statement: "A refusal names the logical artifact and the fix, never the physical storage layout, a credential or a raw stack; a path the user typed may appear, and the detail belongs to the diagnostic path. (general/cli-error-disclosure)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every shipped agent-facing refusal."
  evidence: "engine::package::Stop"

@rule cli/json
  directive: must
  statement: "Keep the human view first; --json gives one compact object with a fixed key order, so a script never parses presentation. (general/cli-machine-output)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every verb that offers a machine form."
  evidence: "--json"

@rule security/paths
  directive: must
  statement: "OWASP and CWE-22: when input becomes a path, decode once, join it to a fixed base, resolve it, and check the result stays inside; never strip dot dot sequences. (general/sec-path-containment)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every path built from input, and the storage key rule."
  evidence: "storage::keyrule"

@rule security/archive
  directive: must
  statement: "Before any write, check every archive entry ctx extracts (an absolute path, a traversal or a link refuses) and every downloaded asset's sum (the machine installer's bare asset against SHA256SUMS, read on stdin by install.sh and compared with Get-FileHash by install.ps1 on Windows, an extension archive against its given sha256 or the computed one pinned); a missing, mismatched or unreadable sum refuses before extraction or placement; the release archive is extracted by hand, never by the installer. (general/sec-archive-entries, install/archive-entry)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: ratified
  scope: "Every archive ctx extracts, and every release asset the machine installer downloads or reads from a local assets folder."
  evidence: "engine::package::cache::contained, install.sh, install.ps1"

@rule install/recovery
  directive: must
  statement: "Transactional install: a failed install leaves a target a rerun can install; keep it uncommitted until compose and every selected extension finish, take back every placed entry and created root file, and restore a pre-existing drawer byte for byte. (install/recovery)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every install, uninstall and update."
  evidence: "engine::package::install::main"

@rule install/probe
  directive: must
  statement: "Read-only catalog and info run no declared probe; an explicit --probe runs it when the human gives the word, and an install still runs it. (install/probe-policy)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "ctx extension catalog and info."
  evidence: "engine::package::verbs"

@rule windows/exe-names
  directive: must
  statement: "The Windows executable and PATH conventions: on Windows a placed entry carries its .exe name, and dispatch matches the invoked base name past a trailing .exe in any case; no bare placed name is looked up. (host/exe-names)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "The Windows build and the placed names."
  evidence: "storage::sys::program_name"

@rule windows/crlf
  directive: must
  statement: "The Windows text conventions: a CRLF checkout reads as LF at every text boundary, a shebang trailing CR is stripped before the interpreter is resolved, and every write is LF. (host/crlf)"
  status: followed
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "Every text boundary on a Windows checkout."
  evidence: "storage::records::parse"

@rule docs/voice
  directive: must
  statement: "Diataxis and the Google developer documentation style: write the guides in the active voice and the second person, keep the four forms apart (tutorial, how-to, reference, explanation), and give each page one form and one audience. (general/doc-voice, general/doc-four-forms, doc/form-audience)"
  status: aspirational
  prevalence: universal
  layer: repo
  provenance: extracted
  scope: "docs/*.md, README.md and base/.contexture/ONBOARDING.md."
  evidence: "docs/"

@rule review/cites-rule
  directive: must
  statement: "Google code review guidance: a review cites the rule it invokes, with its id and source, and shows the fix as code; it fixes what changes behavior, a contract, a guide truth or a test proof, and may name a pure polish with its reason. (rust/r6, general/rev-standard)"
  status: aspirational
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "Every review lane and every task report."
  evidence: "base/.contexture/modules/lane/laws"

@rule review/load-slice
  directive: must
  statement: "Hand an agent the exact sections its task needs at the moment they bind, with one-line facts and exact refs; the full standard stays a reference, never a load. (practice/load-slice)"
  status: aspirational
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "Every dispatched lane and every task brief."
  evidence: "decide_lane_delegate"

@rule install/runtime-shape
  directive: must
  statement: "Keep a machine drawer's runtime as one absolute anchor beside the seven storage and data entries as links relative to it, so moving the machine binary is one re-point: ctx init writes the anchor and the seven links, and ctx migrate's runtime-anchor step normalizes a drawer whose runtime is a link layout that is not that shape (the seven as absolute links of their own), rewriting the eight links and leaving record.format as it is (record format 2 in a current drawer, 1 in one pending migration), since the shape is the runtime's, never the record's; a runtime of plain copied files runs as it stands, a shell era drawer reaches the shape through its format 0 reseed, and a drawer whose seven relative links hang on an anchor that names no runnable binary still reads and writes its record, since the core file driver is called in process, while the anchor stays named where something is started (an extension driver's tools, the move, and a hook's way back) and ctx migrate refuses before the plan naming the one re-point that fixes it, because the freeze it holds and the hooks it runs start through the placed entries. (install/runtime-shape)"
  status: followed
  prevalence: universal
  layer: workspace
  provenance: ratified
  scope: "Every machine drawer's runtime, and every update of one."
  evidence: "anchor::write_running; anchor::anchored; migrate::Step::RuntimeAnchor"
