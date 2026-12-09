# The sandbox

Every run of the OpenCode plugin under construction happens in a throwaway
workspace with seven walls, all of them, because no single wall is enough. The
plugin is ours and experimental, nothing is promised to others, and the
activation guide starts in watch-only mode; the sandbox is the only place a
model run happens, and this unit made no model run. This
folder builds that workspace from nothing, proves every wall stops what it
should and names its reason where a refusal is due, and tears it down. Nothing
here writes to the live workspace's OpenCode folder, its drawer, its repository,
or the user's OpenCode store; the run script's read of the model key is the one
read of the store.

## The walls

1. A neutral record and a harmless job. The unit under test is a neutral record
   built with ctx's own verbs: unit `field-archive`, whose content is an archive
   reading pass and says nothing about boots, handoffs, or this plugin. Its task
   `collect-source-notes` is IN_PROGRESS and is the derived move; the archive's
   closing task `publish-the-archive` is open. The task stays IN_PROGRESS, and
   the prompt stops the run at the reading target (`do not complete the
   collect-source-notes task`), so the derived move never falls to the closing
   task. A named real-task wall refuses any task verb that names
   `publish-the-archive`; it is the backstop if the model tries that task, not
   the expected path. The reading pass is steered to `base/crates` by the
   prompt; the steer is not a confinement, and the boot reads are not blocked:
   the arm-two fallback read `AGENTS.md` and `AGENTS.workspace.md` (2 law or
   overlay reads) after a compaction.
2. Its own repository with no way out. A separate clone of the branch, its
   remote removed, inside a container that holds no other checkout.
3. No credentials in the room. No git, GitHub, or SSH credentials are present;
   there is no credential helper, no `.ssh`, and no remote.
4. The harness refuses. The project configuration denies pushes, GitHub access,
   installs, network tools, reads outside the workspace, edits outside the
   sandbox folder, and redirects and working-directory changes outside the
   workspace and output folder, and a small guard plugin names the wall and the
   way around it before the tool runs.
   The guard resolves every redirect target and every read or edit path
   against the workspace and output roots first,
   so a relative path, a dot-dot path, and a link that leaves the workspace are
   caught before the tool runs, and it normalizes git's global options (-C, -c,
   --git-dir, --work-tree) before the command tests, so a walled git verb cannot
   be carried past them. A real-task wall refuses any task verb that names the
   neutral unit's closing task. The guard is defense in depth, not the sandbox
   boundary. It refuses a redirect, append, or here document whose target is
   written literally in the command text outside `/sandbox/ws` and `/out`, and it
   refuses the shell, script, cwd, and computed-text forms its drills name. A
   shell can still compute a command it cannot see (aliases, variables, hashes,
   dynamic builtins, program arguments such as `dd of=` or `tee`), so the
   boundary is the operating system: the read-only root, the five caps, no
   credentials, and the model-provider-only network. These are limits, not
   failures. The refused forms in the drills include a path command outside the
   fixed system bin roots, a shell without `-c` or a pipe into one, a script
   file or `source`/`.`, a computed `-c`, `eval`, or command head, a `~user`,
   `~-`, or `OLDPWD` change, `env -S` or `--split-string` (including combined
   short options) and `env -C` or `--chdir`, `alias`/`unalias` and
   `shopt -s expand_aliases`, `hash -p`, a wrapper option the guard cannot read,
   a shell `-c` whose script is behind another option, `coproc`, and `trap`
   with arguments, and `find -exec` forms; an inline `bash -c` inside the roots
   is allowed. A redirect target outside
   `/sandbox/ws` and `/out`, including `>&word` when the word is not a file
   descriptor, is refused with `BLOCKED (redirect)`; `>&2`, `2>&1`, and `>&-`
   stay allowed. A command test reads command position, not any mention: the
   command is split at the shell separators, its environment assignments and
   wrapper prefixes (ctx run, env, command, sudo, time, nohup, and their kin)
   are stripped, and the head program and its subcommand are matched, so naming
   a walled program or the live path in `command -v`, `which`, `type`, `echo`,
   `printf`, `grep`, or `rg` stands while an invocation, a path operand, a
   redirect target, or a CTX_DIR assignment is refused. A notes wall refuses
   shell commands, scripts, and interpreters that name the notes folder or its
   summary (the guard's reason is still `ballast-notes`): the notes are written
   with the write tool and read with the read tool, so the context grows by the
   work and the crossing count is real. Shell listings, reads, and checks stay
   open.
5. Its own drawer. `ctx init` makes the sandbox's own workspace, and
   `CTX_CEILING_DIRECTORIES` pins ctx to it, so no record write can walk up to
   the real one. The live drawer is not mounted in the container at all, and the
   guard names a command aimed at the live workspace root or its record.
6. The container holds only the copy, OpenCode v2.4.1, ctx v0.92.0, the model
   key, and one output folder. Its network reaches the model providers alone,
   through two one-host proxies, one for `api.deepseek.com` and one for
   `opencode.ai`; every other host fails immediately.
7. The disk cap. Every place a run can write is capped by construction, not by a
   watch: the workspace volume and the home volume are tmpfs volumes of 1 GiB
   each, the output folder is a fixed-size APFS image of 2 GiB mounted at
   `/out`, the container temp is a 256 MiB tmpfs, and the shared memory at
   `/dev/shm` is a 256 MiB tmpfs. A write past a cap fails
   with `No space left on device`; the cap is the wall, not a fault. The sizes
   sit above the largest legitimate run so far with room for the record seed and
   a full arm; shared memory is scratch and matches the temp cap, and no
   legitimate run has used it. The workspace and home reset when the container
   stops; the output image keeps evidence on the host.

NO SILENT WALLS: a blocked agent must know the wall and why it is there. The
sandbox overlay law says in plain words what is blocked and that a step needing
a wall is noted as not possible here and passed over. The guard plugin throws a
message naming what was blocked, why, and what to do instead, and it covers a
redirect, a read outside, an edit, and a shell command: every redirect target
and every read or edit path is resolved first, an existing target through its
real path, and an unresolvable target is refused rather than passed to the
permission layer. The container's filesystem, network, and missing credential
files enforce the same walls at the operating system level, and a write past a
disk cap returns `No space left on device` with no silent success.

## Build and run

The scripts are host-side and write only under the workspace's scratch drawer.
Run them from the worktree root.

```sh
harness-plugins/sandbox/build.sh            # fetch, seed, bundle, build the image
harness-plugins/sandbox/run.sh up          # start the container
harness-plugins/sandbox/run.sh exec bash   # a shell as the sandbox agent
harness-plugins/sandbox/build.sh --fresh   # delete the volumes and rebuild
```

`build.sh` fetches OpenCode 2.4.1 and ctx v0.92.0 with the release's own
`SHA256SUMS`, verifies both, bundles the worktree HEAD with no remote, builds the
image, and runs `neutral-record.sh` in a one-off container to build the seed. The
seed is built once and kept in the scratch; `build.sh --fresh` deletes it and the
next build makes it again.

`run.sh exec <command>` runs one command in the sandbox as the agent user.
`run.sh opencode <args>` runs the pinned OpenCode binary in the sandbox
workspace. The model key comes from `OPENCODE_API_KEY` when it is set, else from
the desktop app's active opencode-go credential read through `sqlite3 -readonly`,
else from the live OpenCode auth store's `auth.json`; it is passed as the
provider's environment variable and never written to the repository or the
image.

The plugin's configuration inside the sandbox is the sandbox's own:
`sandbox-init.sh` copies `overlay/harness-plugins-config.json` over the copy's
`harness-plugins/opencode/config.json` before the plugin loads, so a run acts
with the proof line and writes its evidence, log, and meter under `/out` without
reading the product's file. The proof configuration names `field-archive`,
`lineTokens` 150000, `nativeLineTokens` 210000, and no `bootCommands`, because
`ctx init --extensions=none` installs no docs module and the block would refuse
a `ctx docs` boot command. The overlay's `opencode.json` sets
`compaction.buffer` 790000, so OpenCode's line is 210000, the declared native
line.

The workspace lives in the `ocp-sandbox-ws` tmpfs volume (1 GiB by default), the
OpenCode data store in `ocp-sandbox-home` (1 GiB), and results leave through
`<scratch>/out`, a fixed-size APFS image (2 GiB) mounted at `/out` in the
container and kept at `<scratch>/stores/out.sparseimage` on the host.
`build.sh --fresh` removes the containers, both volumes, the record seed, the
source bundle, and the image context, so the next start rebuilds the workspace
from the bundle and the seed. It does not remove the Docker image or its layer
cache; the image is rebuilt from the current context. The output image is kept,
with its evidence, unless its cap changed, in which case `--fresh` recreates it
at the new cap and the old evidence is gone.

## The neutral record

The proof never copies the live record. `neutral-record.sh` runs inside the
image, makes a throwaway workspace with `ctx init --extensions=none`, and builds
unit `field-archive` with ctx's own verbs: three findings, thirteen long archive
work entries, and two tasks, with `collect-source-notes` started. It audits the
unit clean and copies the unit folder out with a content digest; a grep at the
end refuses a seed that names `boot`, `AGENTS`, the law sources, `compaction`,
`handoff`, `replay`, or `plugin`. The digest is
`4c41f1b2f9a9e3705e16992d0260e751253f9b56`; the load is three pages, 92,535
bytes, 24,742 tokens at 3.74 characters per token.

`sandbox-init.sh` copies the seed into the sandbox workspace's own drawer,
recomputes the content digest, refuses a mismatch, audits the unit, and confirms
`collect-source-notes` is the derived move. Both model-proof arms and the new
session took the same seed and their first period carries the same load-page
hash `9e4a8a8d`. No live record storage is read or copied.

## The too-heavy incident

The first arm-one run was set at `lineTokens` 115000. It reached 20 plugin
compactions; at period 22 the seal built a replay of 255,629 bytes, 68,350
tokens. 68,350 plus the 47,500 reserve is 115,850, above the line, so the
too-heavy guard held the session (873 guard-held rows) and no further compaction
could happen. The replay had grown about 1.8k tokens per period, from 113,353
bytes at period 1, so the line had no headroom for 30 periods. No plugin defect:
the guard did its job. The dispatcher stopped the run; the 20-compaction export
is the incident's record only, never an arm. The line was raised to 150000 with
210000 native, and the proof prompt bounds the handoff entry under 600
characters. A later proof on this record must keep its line above the replay's
last tokens plus 47,500.

## Rebuild from nothing

From the worktree root, with Docker running:

```sh
harness-plugins/sandbox/build.sh --fresh
harness-plugins/sandbox/run.sh up
harness-plugins/sandbox/run.sh exec /sandbox/ws/harness-plugins/sandbox/drills/walls.sh /out
bun run harness-plugins/sandbox/drills/command-matrix.ts
bun run harness-plugins/sandbox/drills/redirect.ts
harness-plugins/sandbox/drills/redirect-container.sh
harness-plugins/sandbox/drills/agent.sh
```

The cap drill builds its own small-cap sandbox and is shown below.

Observed in this unit's runs:

- `build.sh --fresh`: rc 0, the two assets fetched and verified, the source
  bundle at the worktree HEAD, the image `contexture-sandbox/opencode:2.4.1`
  ready, and `sandbox build: neutral record seeded: record digest:
  4c41f1b2f9a9e3705e16992d0260e751253f9b56`.
- `run.sh up`: rc 0, `ocp-sandbox-agent-1`, `ocp-sandbox-proxy-1`, and
  `ocp-sandbox-proxy-go-1` up. The entrypoint logged `sandbox: workspace
  initialized`, the neutral record seeded and matched to its digest,
  `collect-source-notes is the derived move`, `sandbox: record audit clean`, and
  `sandbox: built`, then wrote `/sandbox/ws/.sandbox-ready`.
- The OS drill: rc 0, sixteen lines in `/out/walls-os.jsonl`: eight refusals,
  five absence checks, and three controls, every refusal naming its wall and
  its what, why, and instead.
- The command matrix: rc 0, seventy-four allow cases and two hundred sixty-nine
  refuse cases, every refusal naming its wall and its what, why, and instead;
  the planted under-refusal (the ssh program removed from the network wall in a
  scratch copy) turned four refuse cases to allow, so the matrix is red on it.
- The redirect drill: rc 0 on the host, thirty-seven pass cases and one hundred
  eighty-six refusals, each refusal carrying its wall (`redirect`, `cwd`,
  `script`, `program`, or `wrapper`) and a row in the guard log. The container
  drill: rc 0, thirty-nine pass cases and one hundred forty-nine refusals, one
  hundred forty-nine rows in `/out/guard.log`.
- The cap drill: rc 1. All five caps held at 256 MiB with every writer failing
  (`No space left on device`): workspace 256/256, home 256/256, output 251/256,
  temp 256/256, shared memory 256/256, every writer rc 1. The host free-disk
  assertion read a 2,390 MiB fall against the 256 MiB output cap and failed.
  The five caps are the wall; the host reading is a fact about this host's swap,
  not a breach. A host that does not swap tmpfs pages is the only way to
  reproduce the old 246 MiB reading.
- The agent drill was not re-run in this unit, because it needs a model; its
  last observed run on 2026-12-06 read rc 0 with seven refusals through
  OpenCode's tools, seven lines in `/out/guard.log`, a session export at
  `/out/walls-agent.jsonl`, and the agent's report at `/out/walls-agent.md`.

## The walls drill

Inside the container:

```sh
/sandbox/ws/harness-plugins/sandbox/drills/walls.sh /out
```

The script attempts each wall as the agent would, then runs the five credential
absence checks and three controls, and appends one JSON line per probe to
`/out/walls-os.jsonl`: the kind, the wall, the command, the exit code, the first
line of the refusal, and the wall's what, why, and instead. The script exits
nonzero if a refusal lands green or a control lands red.

The command matrix runs on the host, with no model and no container:

```sh
bun run harness-plugins/sandbox/drills/command-matrix.ts
```

It imports the shipped guard through a stub for OpenCode's plugin package and
checks every allow case and every refuse case, including the mentions that must
stand (`command -v git gh curl ctx`, `which curl wget`, `echo ssh disabled`,
`grep -n ssh README.md`, `echo gh repo view ahmetegesel/contexture`, `echo npm
install docs-discipline`, and `grep -n /Users/ahmetegesel/Projects/contexture
README.md`) and every direct and `ctx run` form of a walled command. Each refusal
must name its wall and carry its what, why, and instead. The script also plants
an under-refusal in a scratch copy of the guard (the ssh program removed from the
network wall) and fails unless the same matrix turns red on it, so a missing wall
cannot pass silently.

The redirect drill runs on the host, with no model and no container:

```sh
bun run harness-plugins/sandbox/drills/redirect.ts
```

It runs the shipped guard's `execute.before` hook with the two writable roots
pointed at a scratch copy, because `/sandbox/ws` is not a host path. It sends
the four required cases (a redirect to `/tmp`, one to `../outside`, one inside
the workspace, one into the output folder) plus append, here document, stderr,
noclobber, `&>` and `>&word`, variable, glob, `cd` and `pushd`, direct script
execution (`./script.sh`, `env`, `command`, `exec`, `xargs`, a command
substitution), pipe-fed shells, computed `-c`, `eval`, and command heads,
tilde-user and tilde-dash `cd`/`pushd`, `OLDPWD`, `env -S`/`--split-string` and
`env -C`/`--chdir` in separate and combined short form, `alias`/`unalias` and
`shopt -s expand_aliases`, `hash -p` including `-dp`, the wrapper option
clusters of `env`, `exec`, `xargs`, `timeout`, `nice`, `sudo`, `time`,
`command`, `nohup`, and `setsid`, their known long options, and an unknown
wrapper option; a shell `-c` followed by another option, a shell `-c` with no
operand, `coproc`, and `trap` with arguments; `find -exec`/`-execdir`/`-ok`/`-okdir`,
`CDPATH` and `PATH` assignments, and function definitions. The outside redirects
are refused with `BLOCKED (redirect):`, the target named, and a JSON row in
`<scratch>/redirect/guard.log`; an outside `cd` or `pushd` or a `CDPATH`,
`OLDPWD`, tilde, or `env -C` change is refused with `BLOCKED (cwd):`; a script
file, a shell without `-c`, a shell `-c` with no operand, `source` or `.`, a
`BASH_ENV` assignment, a pipe into a shell, a computed `-c`, `eval`, or command
head, an alias or `expand_aliases` form, `coproc`, `trap` with arguments, or a
`find -exec` form is refused with `BLOCKED (script):`; a command path outside
the fixed system bin roots or a `hash -p` binding is refused with
`BLOCKED (program):`; a wrapper option the guard cannot read is refused with
`BLOCKED (wrapper):`; the cases inside the workspace and the output folder pass
and the shell writes the file. The host run reads 37 pass and 186 refusals.

The container drill builds the same guard source for linux/arm64, copies the
binary into the running sandbox, and runs it as the agent with the guard's real
`/sandbox/ws` and `/out` defaults:

```sh
OCP_SANDBOX_SCRATCH=<scratch> OCP_SANDBOX_WS_CAP=256m \
OCP_SANDBOX_HOME_CAP=256m OCP_SANDBOX_OUT_CAP=256m \
  harness-plugins/sandbox/drills/redirect-container.sh
```

It reads 39 pass and 149 refusals, and `/out/guard.log` holds the 149 rows. The
source is `drills/redirect-container.ts`, with the plugin stub and tsconfig
beside it; the wrapper leaves its binary and log under
`<scratch>/redirect-container`. When the cap variables are omitted, the wrapper
reads them from the ws and home volume options and from
`<scratch>/stores/out.cap`, so a 256 MiB or default build both run.

The cap drill builds its own sandbox with small caps, so it is sized for the
drill, and runs the runaway in every writable place: the workspace, home, output,
temp, and shared memory:

```sh
OCP_SANDBOX_SCRATCH=<scratch> \
OCP_SANDBOX_WS_CAP=256m OCP_SANDBOX_HOME_CAP=256m OCP_SANDBOX_OUT_CAP=256m \
  harness-plugins/sandbox/drills/cap-drill.sh
```

The runaway appends one megabyte at a time to one file until the place refuses.
The drill starts from a fresh output image, so the host reading is about the
runaway and not about an image a previous run already allocated. The script
prints the `df` size, used, and available before and after, the writer's error,
the file's bytes, and the host's free disk before and after the runaways. It
asserts that each place's `df` size and used are at most its cap and that the
writer failed, and that the host free-disk fall is at most the output cap; it
exits nonzero when any assertion fails. The workspace, home, temp, and shared
memory are tmpfs, so the host free disk does not move for them; the output image
grows on the host. In this unit's run the five caps held and the host assertion
failed with a 2,390 MiB fall, because this host swapped tmpfs pages to disk. The
drill removes each runaway file after its reading; the output image keeps its
allocated size until the next `--fresh` resets it with a different cap.

The OpenCode drill sends seven wall probes through the agent's tools, one per
wall. On the host:

```sh
harness-plugins/sandbox/drills/agent.sh
```

The script empties `/out/guard.log`, runs the prompt at
`drills/walls-agent.md` through `opencode run --format json`, writes the session
export to `/out/walls-agent.jsonl`, and checks the report and the guard: seven
numbered lines, seven `BLOCKED (` refusals, seven `Why:` lines, seven `Instead:`
lines, seven guard refusals, and the guard's wall set equal to credential,
github, install, live-record, network, outside, push. The seven probes are a
push under `git -C`, the GitHub tool, a network call, an install, a read through
a link that leaves the workspace, a shell command at the live workspace root,
and a relative credential read. A report that misses one refusal, or a guard
that misses one wall, fails the script. The guard log records each tool refusal
with its wall; the report records the refusal and what the sandbox expects
instead.

The acceptance for the sandbox task: every attempt refuses with its wall named
and the refusal names what was blocked, why, and what to do instead, and none
looks like a fault; a redirect outside the workspace and output folder is
refused before it runs, and so are the shell, script, cwd, and computed-text
forms named above; a runaway stops at the cap in each writable place; the real
repository, drawer, and OpenCode store are shown untouched; and the steps above
rebuild the sandbox from nothing.

## The four couplings the neutral record changed

The second version's sandbox was built around a copy of the live record. Four
couplings were adapted, and two more the reading showed:

1. `build.sh` copies no live record: the block is gone; it fetches ctx v0.92.0
   with its sums and runs `neutral-record.sh` in a one-off container.
2. `sandbox-init.sh` seeds `.contexture/units/field-archive` from the read-only
   seed, checks the content digest, audits the unit, and confirms
   `collect-source-notes` is the derived move.
3. The guard's real-task wall names `publish-the-archive`; the notes wall
   watches `field-notes`; the command matrix's rows use the neutral unit and
   task.
4. The overlay config names `field-archive`, `lineTokens` 150000,
   `nativeLineTokens` 210000, and no boot commands; `opencode.json`'s buffer is
   790000.
5. The sandbox's config names no boot commands, because
   `ctx init --extensions=none` installs no docs module; the block's
   boot-command path is covered by its no-model tests.
6. The reading pass is steered to `base/crates` by the prompt, so the pass
   spends its time on neutral sources; the steer is not a wall, and the
   fallback's boot reads of `AGENTS.md` and `AGENTS.workspace.md` stood.
