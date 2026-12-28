# One wave, step one: census and timings

Tracked results and the commands that produce them for the record wave's first task.

## Scratch copy

The master workspace's format-1 data was copied, read-only with respect to the live drawer, into the unit's scratch drawer:

```
.contexture/tmp/one-wave/step-one/workspace
```

The copy holds `.contexture/{units,docs,store,ideas,modules,extensions,rhythms,laws,config,storage,ONBOARDING.md}` and a `runtime` symlink to the installed `ctx` binary, so every command in this file runs through the scratch copy without touching the live drawer. `ctx unit diagnose` in the scratch copy reports contract 5 (posix 5.0.0), record format 1, 14 active units.

## Census

Run from the workspace root:

```
bun one-wave/census.ts .contexture/tmp/one-wave/step-one/workspace --out=one-wave/results/counts.json
```

The tool is read-only. It parses the format-1 markdown shapes at the column-0 block heads, the same boundaries the core model uses:

- units: one folder per unit under `.contexture/units`, state status ACTIVE or CLOSED;
- tasks: `@task` items in `backlog.md`, the first `STATUS:` field, defaulting to TODO;
- findings: `@finding` items in `knowledge.md`, and SUPERSEDES links;
- entries: `@entry` items in `journal.md`, live or closed by a later entry's `CLOSES` or `SUPERSEDES` target, anchors (`@anchor`) as period markers;
- lanes: one folder per lane under a unit's `lanes/`, its `recipe.md`, `journal.md`, and `report.md` files, the lane journal entries and anchors;
- odd items: column-0 block heads in `backlog.md` or `knowledge.md` that are neither `@task` nor `@finding`;
- docs: top-level `@<kind>` blocks and their `  - ` list entries by kind under `.contexture/docs`;
- store: declaration files under `.contexture/store/containers`, records by container under the other `.contexture/store` folders, and the detail container separately;
- ideas: files under `.contexture/ideas`, status OPEN, PICKED, or DROPPED;
- rhythms: `.md` files under `.contexture/rhythms` and `.contexture/extensions/rhythms` as files left alone.

A second run writes the same bytes.

## Timings

Run from the workspace root:

```
bun one-wave/timings.ts .contexture/tmp/one-wave/step-one/workspace --ctx=/Users/ahmetegesel/.local/bin/ctx --out=one-wave/results/timings.json
```

Three runs of each fixed probe on the format-1 scratch copy with the installed 0.95.1 build:

- `unit_load`: `ctx unit load portable-runtime` (the heaviest active unit);
- `get_one_task`: `ctx unit get unified-ecosystem/task/build-the-record-as-pieces`;
- `unit_list`: `ctx unit list`;
- `search`: `ctx unit search record --limit=20`;
- `refs_to`: `ctx unit refs-to unified-ecosystem/task/build-the-record-as-pieces`;
- `docs_query`: `ctx docs query workspace the-record`;
- `docs_write`: `ctx docs replace workspace store --old=The store module 1.2.0 --new="The store module 1.2.0 timing probe" --count=1`, each run on a fresh copy of the scratch workspace so the write starts from equal bytes.

The output records the binary, version, SHA-256, each of the three run times in milliseconds, their median, minimum, and maximum, and each run's exit code.
