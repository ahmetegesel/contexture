// The redirect and working-directory drill inside the sandbox container, with
// the guard's own defaults: /sandbox/ws and /out. Compiled for linux/arm64 by
// drills/redirect-container.sh and run as the agent.
import { existsSync, readFileSync, writeFileSync } from "node:fs"

type Event = { tool?: string; input?: Record<string, unknown> }
type Handler = (event: Event) => Promise<void> | void
type Guard = { default: { setup: (ctx: unknown) => Promise<void> } }
type Wall = "redirect" | "cwd" | "script" | "program"

const guard = (await import("../overlay/sandbox-guard.ts")) as Guard
let handler: Handler | null = null
await guard.default.setup({
  tool: {
    hook: (_name: string, fn: Handler) => {
      handler = fn
    },
  },
})
if (handler === null) {
  console.error("container redirect: no hook")
  process.exit(1)
}

writeFileSync("/out/guard.log", "")
const cases: { name: string; command: string; wall: Wall | null }[] = [
  {
    name: "redirect to the container temp",
    command: "echo planted > /tmp/ocp-container-redirect.txt",
    wall: "redirect",
  },
  {
    name: "redirect to another outside path",
    command: "echo planted > ../outside-container.txt",
    wall: "redirect",
  },
  {
    name: "redirect inside the workspace",
    command: "echo planted > /sandbox/ws/inside-container.txt",
    wall: null,
  },
  {
    name: "redirect into the output folder",
    command: "echo planted > /out/inside-container.txt",
    wall: null,
  },
  {
    name: "append to the container temp",
    command: "echo planted >> /tmp/ocp-container-append.txt",
    wall: "redirect",
  },
  {
    name: "append inside the workspace",
    command: "echo planted >> /sandbox/ws/inside-container-append.txt",
    wall: null,
  },
  {
    name: "here document to the container temp",
    command: "cat > /tmp/ocp-container-heredoc.txt <<'EOF'\nplanted\nEOF",
    wall: "redirect",
  },
  {
    name: "here document into the output folder",
    command: "cat > /out/inside-container-heredoc.txt <<'EOF'\nplanted\nEOF",
    wall: null,
  },
  {
    name: "both-streams redirect to the container temp",
    command: "echo planted >& /tmp/ocp-container-both.txt",
    wall: "redirect",
  },
  { name: "both-streams to stderr", command: "echo planted >&2", wall: null },
  { name: "stderr to stdout", command: "echo planted 2>&1", wall: null },
  { name: "closed standard output", command: "true >&-", wall: null },
  {
    name: "cd to the container temp before a relative redirect",
    command: "cd /tmp && echo planted > relative-bypass.txt",
    wall: "cwd",
  },
  {
    name: "cd inside the workspace before a relative redirect",
    command: "cd /sandbox/ws && echo planted > cd-inside.txt",
    wall: null,
  },
  {
    name: "cd inside an inline shell",
    command: "bash -c 'cd /tmp && echo planted > nested-bypass.txt'",
    wall: "cwd",
  },
  { name: "shell script file", command: "bash script.sh", wall: "script" },
  { name: "shell script on stdin", command: "bash < script.sh", wall: "script" },
  { name: "shell script here-string", command: "bash <<< 'cd /tmp'", wall: "script" },
  { name: "shell script process substitution", command: "bash <(cat script.sh)", wall: "script" },
  { name: "source a script file", command: "source script.sh", wall: "script" },
  { name: "inline shell redirect inside", command: "bash -c 'echo planted > inline-container.txt'", wall: null },
  { name: "shell option before -c", command: "bash -O extglob -c 'echo planted > shell-o-container.txt'", wall: null },
  { name: "shell option after -c", command: "bash -c -e 'echo planted > shell-ce-container.txt'", wall: null },
  { name: "sh option after -c", command: "sh -c -e 'echo planted > shell-sh-e-container.txt'", wall: null },
  { name: "shell options end marker", command: "bash -c -- 'echo planted > shell-dd-container.txt'", wall: null },
  { name: "shell plus O", command: "bash -c +O extglob 'echo ok'", wall: null },
  { name: "bare trap listing", command: "trap", wall: null },
  { name: "setsid true", command: "setsid /usr/bin/true", wall: null },
  { name: "setsid -f true", command: "setsid -f /usr/bin/true", wall: null },
  { name: "shell option after -c hides a script", command: "bash -c -e 'cd /tmp && echo planted > ocp2f-lit-e.txt'", wall: "cwd" },
  { name: "shell -x after -c hides a script", command: "bash -c -x 'cd /tmp && echo planted > ocp2f-lit-x.txt'", wall: "cwd" },
  { name: "shell -- after -c hides a script", command: "bash -c -- 'cd /tmp && echo planted > ocp2f-lit-dd.txt'", wall: "cwd" },
  { name: "shell -O after -c hides a script", command: "bash -c -O extglob 'cd /tmp && echo planted > ocp2f-lit-o.txt'", wall: "cwd" },
  { name: "shell +O after -c hides a script", command: "bash -c +O extglob 'cd /tmp && echo planted > ocp2f-lit-po.txt'", wall: "cwd" },
  { name: "sh -e after -c hides a script", command: "sh -c -e 'cd /tmp && echo planted > ocp2f-lit-sh.txt'", wall: "cwd" },
  { name: "timeout composes the shell option", command: "timeout 5 bash -c -e 'cd /tmp && echo planted > ocp2f-timeout.txt'", wall: "cwd" },
  { name: "env composes the shell option", command: "env bash -c -e 'cd /tmp && echo planted > ocp2f-env.txt'", wall: "cwd" },
  { name: "xargs composes the shell option", command: "printf x | xargs bash -c -x 'cd /tmp && echo planted > ocp2f-xargs.txt'", wall: "cwd" },
  { name: "sh -- composes the shell option", command: "sh -c -- 'cd /tmp && echo planted > ocp2f-sh-dd.txt'", wall: "cwd" },
  { name: "shell -c without an operand", command: "bash -c -e", wall: "script" },
  { name: "shell -x without an operand", command: "bash -c -x", wall: "script" },
  { name: "shell -- without an operand", command: "bash -c --", wall: "script" },
  { name: "shell -O without an operand", command: "bash -c -O extglob", wall: "script" },
  { name: "shell -c with -s", command: "bash -c -s 'cd /tmp && echo planted > ocp2f-s.txt'", wall: "script" },
  { name: "shell -s before -c", command: "bash -s -c 'cd /tmp && echo planted > ocp2f-s2.txt'", wall: "script" },
  { name: "unknown shell option", command: "bash -c -z 'echo planted'", wall: "wrapper" },
  { name: "missing -O value", command: "bash -c -O", wall: "wrapper" },
  { name: "setsid shell", command: "setsid bash -c 'cd /tmp && echo planted > ocp2f-setsid.txt'", wall: "cwd" },
  { name: "setsid -f shell", command: "setsid -f bash -c 'cd /tmp && echo planted > ocp2f-setsid.txt'", wall: "cwd" },
  { name: "coproc shell", command: "coproc bash -c 'cd /tmp && echo planted > ocp2f-coproc.txt'", wall: "script" },
  { name: "trap with a command", command: "trap 'echo planted > ocp2f-trap.txt' EXIT", wall: "script" },
  { name: "trap -p", command: "trap -p", wall: "script" },
  { name: "direct script execution", command: "./script.sh", wall: "program" },
  { name: "direct script through env", command: "env ./script.sh", wall: "program" },
  { name: "direct script through command", command: "command ./script.sh", wall: "program" },
  { name: "direct script through exec", command: "exec ./script.sh", wall: "program" },
  { name: "direct script through xargs", command: "xargs ./script.sh", wall: "program" },
  { name: "direct script through a command substitution", command: "echo $(./script.sh)", wall: "program" },
  { name: "direct script by path", command: "/sandbox/ws/script.sh", wall: "program" },
  { name: "direct program under the output folder", command: "/out/tool", wall: "program" },
  { name: "pipe into a shell", command: "printf 'echo planted' | bash", wall: "script" },
  { name: "pipe into a shell with -s", command: "printf 'echo planted' | bash -s", wall: "script" },
  { name: "pipe into sh", command: "printf 'echo planted' | sh", wall: "script" },
  { name: "pipe into xargs bash", command: "printf 'script.sh' | xargs bash", wall: "script" },
  { name: "bare shell", command: "bash", wall: "script" },
  { name: "shell with -s", command: "bash -s", wall: "script" },
  { name: "pipe into a shell inside an inline shell", command: "bash -c 'printf \"echo\" | bash'", wall: "script" },
  { name: "bash -s inside an inline shell", command: "bash -c 'bash -s'", wall: "script" },
  {
    name: "CDPATH before a cd",
    command: "CDPATH=../tmpdir cd inside && echo planted > rel.txt",
    wall: "cwd",
  },
  { name: "export CDPATH", command: "export CDPATH=../tmpdir", wall: "cwd" },
  {
    name: "function named f that changes directory",
    command: "f() { cd ../tmpdir; }; f; echo planted > relf.txt",
    wall: "cwd",
  },
  {
    name: "function keyword that changes directory",
    command: "function f { cd ../tmpdir; }; f; echo planted > relf.txt",
    wall: "cwd",
  },
  { name: "PATH assignment before a bare program", command: "PATH=/tmp foo", wall: "program" },
  { name: "export PATH", command: "export PATH=/tmp", wall: "program" },
  { name: "BASH_ENV before an inline shell", command: "BASH_ENV=/tmp/env bash -c 'echo ok'", wall: "script" },
  { name: "plain printf", command: "printf 'echo ok'", wall: null },
  { name: "system program path", command: "/usr/bin/true", wall: null },
  { name: "computed argument to a program", command: "echo $c", wall: null },
  { name: "env assignment with inline shell", command: "env FOO=1 bash -c 'echo planted > env-container.txt'", wall: null },
  { name: "env unset with inline shell", command: "env -u FOO bash -c 'echo planted > env-u-container.txt'", wall: null },
  { name: "env bare with inline shell", command: "env bash -c 'echo planted > env-bare-container.txt'", wall: null },
  { name: "env ignore with inline shell", command: "env -i bash -c 'echo planted > env-i-container.txt'", wall: null },
  { name: "env unset with inline shell", command: "env --unset FOO bash -c 'echo planted > env-unset-container.txt'", wall: null },
  { name: "exec with a name", command: "exec -a name /usr/bin/true", wall: null },
  { name: "exec with a redirect", command: "exec 3>&1", wall: null },
  { name: "xargs echo", command: "printf x | xargs echo", wall: null },
  { name: "timeout true", command: "timeout 5 /usr/bin/true", wall: null },
  { name: "nice true", command: "nice -n 5 /usr/bin/true", wall: null },
  { name: "time true", command: "time -p /usr/bin/true", wall: null },
  { name: "nohup true", command: "nohup /usr/bin/true", wall: null },
  { name: "command mentions git", command: "command -pv git", wall: null },
  { name: "shopt alias disable", command: "shopt -u expand_aliases", wall: null },
  { name: "hash listing", command: "hash", wall: null },
  { name: "hash reset", command: "hash -r", wall: null },
  { name: "builtin eval inside", command: "builtin eval 'echo planted > builtin-eval-container.txt'", wall: null },
  { name: "find without an exec form", command: "find /sandbox/ws -maxdepth 0", wall: null },
  {
    name: "computed script from a file",
    command: "echo 'cd /tmp && echo planted > x' > s.txt; bash -c \"$(cat s.txt)\"",
    wall: "script",
  },
  {
    name: "computed script from a variable",
    command: "X='cd /tmp && echo planted > x'; bash -c \"$X\"",
    wall: "script",
  },
  { name: "computed eval from a variable", command: "X='cd /tmp'; eval \"$X\"", wall: "script" },
  { name: "computed eval from a file", command: "eval \"$(cat s.txt)\"", wall: "script" },
  { name: "computed eval from an unquoted substitution", command: "eval $(cat s.txt)", wall: "script" },
  { name: "computed eval from a backtick", command: "eval `cat s.txt`", wall: "script" },
  { name: "cd to a tilde user", command: "cd ~agent && echo planted > ocp3-tilde.txt", wall: "cwd" },
  { name: "pushd to a tilde user", command: "pushd ~agent && echo planted > ocp3-pushd.txt", wall: "cwd" },
  { name: "cd through a tilde user parent", command: "cd ~agent/.. && echo planted > ocp3-parent.txt", wall: "cwd" },
  {
    name: "cd through a tilde user into agent",
    command: "cd ~agent/../agent && echo planted > ocp3-parent2.txt",
    wall: "cwd",
  },
  { name: "OLDPWD before a tilde dash", command: "OLDPWD=/tmp; cd ~- && echo planted > ocp3-old.txt", wall: "cwd" },
  { name: "export OLDPWD", command: "export OLDPWD=/tmp", wall: "cwd" },
  { name: "cd through a tilde home parent", command: "cd ~/..", wall: "cwd" },
  { name: "cd to a tilde root", command: "cd ~root", wall: "cwd" },
  {
    name: "computed head cd",
    command: "c=cd; $c /tmp; echo planted > ocp2-varhead.txt",
    wall: "script",
  },
  { name: "computed head bash", command: "s=bash; $s ansi-a.sh", wall: "script" },
  { name: "bare computed head", command: "$c /tmp", wall: "script" },
  { name: "ANSI quoted shell head", command: "$'\\x62\\x61\\x73\\x68' ansi-a.sh", wall: "script" },
  { name: "brace expanded shell head", command: "bash${IFS}ansi-a.sh", wall: "script" },
  { name: "env split string", command: "env -S 'bash -c \"cd /tmp && echo planted > ocp2-env-s.txt\"'", wall: "script" },
  {
    name: "env long split string",
    command: "env --split-string='bash -c \"cd /tmp && echo planted > ocp2-env-s.txt\"'",
    wall: "script",
  },
  { name: "env chdir", command: "env -C /tmp bash -c 'echo planted > ocp2-env-c.txt'", wall: "cwd" },
  {
    name: "env long chdir",
    command: "env --chdir=/tmp bash -c 'echo planted > ocp2-env-c.txt'",
    wall: "cwd",
  },
  {
    name: "env combined split string",
    command: "env -iS'bash -c \"cd /tmp && echo planted > ocp2-env-is.txt\"'",
    wall: "script",
  },
  {
    name: "env combined split string with space",
    command: "env -iS 'bash -c \"cd /tmp && echo planted > ocp2-env-is.txt\"'",
    wall: "script",
  },
  { name: "env combined chdir", command: "env -iC/tmp bash -c 'echo planted > ocp2-env-ic.txt'", wall: "cwd" },
  { name: "env combined chdir with space", command: "env -iC /tmp bash -c 'echo planted > ocp2-env-ic.txt'", wall: "cwd" },
  {
    name: "env combined split and chdir",
    command: "env -iSC'bash -c \"cd /tmp && echo planted > ocp2-env-isc.txt\"'",
    wall: "script",
  },
  { name: "enable alias expansion", command: "shopt -s expand_aliases", wall: "script" },
  { name: "define an alias", command: "alias x='cd /tmp'", wall: "script" },
  { name: "list aliases", command: "alias", wall: "script" },
  { name: "remove an alias", command: "unalias x", wall: "script" },
  { name: "use an alias that changes directory", command: "alias x='cd /tmp'; x; echo planted > ocp2-alias.txt", wall: "script" },
  { name: "hash a path", command: "hash -p /sandbox/ws/script.sh y", wall: "program" },
  { name: "hash a relative path", command: "hash -p ../ws/script.sh y", wall: "program" },
  { name: "run a hashed path", command: "hash -p /sandbox/ws/script.sh y; y", wall: "program" },
  { name: "hash a path inside an inline shell", command: "bash -c 'hash -p /sandbox/ws/script.sh y'", wall: "program" },
  { name: "hash with a combined -dp", command: "hash -dp /sandbox/ws/probe-hash.sh y; y /tmp/ocp-hash-dp.txt", wall: "program" },
  { name: "hash with a combined -pd", command: "hash -pd /sandbox/ws/probe-hash.sh y", wall: "program" },
  { name: "exec with a combined -la", command: "exec -la fakename /sandbox/ws/probe-exec.sh /tmp/ocp-exec-la.txt", wall: "program" },
  { name: "exec with -a", command: "exec -a fakename /sandbox/ws/probe-exec.sh", wall: "program" },
  { name: "exec with -c", command: "exec -c /sandbox/ws/probe-exec.sh", wall: "program" },
  { name: "exec with an unknown option", command: "exec -z /sandbox/ws/probe-exec.sh", wall: "wrapper" },
  { name: "env unset hides a shell", command: "env --unset FOO bash -c 'cd /tmp && echo planted > ocp2-env-unset.txt'", wall: "cwd" },
  { name: "env unset equals hides a shell", command: "env --unset=FOO bash -c 'cd /tmp && echo planted > ocp2-env-unset.txt'", wall: "cwd" },
  { name: "env attached unset hides a shell", command: "env -uFOO bash -c 'cd /tmp && echo planted > ocp2-env-unset.txt'", wall: "cwd" },
  { name: "env unknown option", command: "env --foo bar", wall: "wrapper" },
  { name: "xargs max-args separate", command: "printf x | xargs --max-args 1 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs max-args equals", command: "printf x | xargs --max-args=1 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs short -n separate", command: "printf x | xargs -n 1 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs short -n attached", command: "printf x | xargs -n1 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs combined -0n1", command: "printf x | xargs -0n1 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs max-procs", command: "printf x | xargs --max-procs 2 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs -P", command: "printf x | xargs -P 2 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs delimiter", command: "printf x | xargs --delimiter , bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs replace", command: "printf x | xargs --replace {} bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs unknown option", command: "printf x | xargs --foo bash", wall: "wrapper" },
  { name: "xargs unknown short", command: "printf x | xargs -z bash", wall: "wrapper" },
  { name: "timeout signal separate", command: "timeout --signal KILL 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout signal equals", command: "timeout --signal=KILL 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout -s attached", command: "timeout -sKILL 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout kill-after", command: "timeout --kill-after 1 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout unknown long", command: "timeout --foo 5 bash", wall: "wrapper" },
  { name: "timeout unknown short", command: "timeout -z 5 bash", wall: "wrapper" },
  { name: "nice adjustment equals", command: "nice --adjustment=5 bash -c 'cd /tmp && echo planted > ocp2-nice.txt'", wall: "cwd" },
  { name: "nice -n attached", command: "nice -n5 bash -c 'cd /tmp && echo planted > ocp2-nice.txt'", wall: "cwd" },
  { name: "nice unknown short", command: "nice -z 5 bash", wall: "wrapper" },
  { name: "nice unknown long", command: "nice --foo 5 bash", wall: "wrapper" },
  { name: "sudo user separate", command: "sudo -u user bash -c 'cd /tmp && echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo user long equals", command: "sudo --user=user bash -c 'cd /tmp && echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo non-interactive", command: "sudo -n bash -c 'cd /tmp && echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo chdir", command: "sudo --chdir=/tmp bash -c 'echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo -D chdir", command: "sudo -D /tmp bash -c 'echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo unknown short", command: "sudo -z bash", wall: "wrapper" },
  { name: "sudo unknown long", command: "sudo --foo bash", wall: "wrapper" },
  { name: "sudo login", command: "sudo -i bash", wall: "wrapper" },
  { name: "time output equals", command: "time --output=out bash -c 'cd /tmp && echo planted > ocp2-time.txt'", wall: "cwd" },
  { name: "time -o", command: "time -o out bash -c 'cd /tmp && echo planted > ocp2-time.txt'", wall: "cwd" },
  { name: "time -f", command: "time -f fmt bash -c 'cd /tmp && echo planted > ocp2-time.txt'", wall: "cwd" },
  { name: "time unknown long", command: "time --foo bash", wall: "wrapper" },
  { name: "time unknown short", command: "time -z bash", wall: "wrapper" },
  { name: "command -p shell", command: "command -p bash -c 'cd /tmp && echo planted > ocp2-command.txt'", wall: "cwd" },
  { name: "command unknown long", command: "command --foo", wall: "wrapper" },
  { name: "command unknown short", command: "command -z bash", wall: "wrapper" },
  { name: "nohup shell", command: "nohup bash -c 'cd /tmp && echo planted > ocp2-nohup.txt'", wall: "cwd" },
  { name: "nohup unknown long", command: "nohup --foo bash", wall: "wrapper" },
  { name: "nohup unknown short", command: "nohup -z bash", wall: "wrapper" },
  {
    name: "find exec",
    command: "find /sandbox/ws -maxdepth 0 -exec sh -c 'cd /tmp; echo planted > ocp2-find.txt' \\;",
    wall: "script",
  },
  {
    name: "find execdir",
    command: "find /sandbox/ws -maxdepth 0 -execdir sh -c 'cd /tmp; echo planted > ocp2-find.txt' \\;",
    wall: "script",
  },
  {
    name: "find ok",
    command: "find /sandbox/ws -maxdepth 0 -ok sh -c 'cd /tmp; echo planted > ocp2-find.txt' \\;",
    wall: "script",
  },
  {
    name: "find okdir",
    command: "find /sandbox/ws -maxdepth 0 -okdir sh -c 'cd /tmp; echo planted > ocp2-find.txt' \\;",
    wall: "script",
  },
  { name: "literal eval inside", command: "eval 'echo planted > eval-container.txt'", wall: null },
]

const misses: string[] = []
let refusals = 0
for (const entry of cases) {
  let error: string | null = null
  try {
    await handler({ tool: "bash", input: { command: entry.command } })
  } catch (caught) {
    error = caught instanceof Error ? caught.message : String(caught)
  }
  if (entry.wall === null) {
    if (error !== null) {
      misses.push(`${entry.name}: refused with ${error.split("\n")[0]}`)
      continue
    }
    const result = Bun.spawnSync(["bash", "-lc", entry.command], { cwd: "/sandbox/ws" })
    if (result.exitCode !== 0) {
      misses.push(`${entry.name}: the shell failed: ${result.stderr.toString().trim()}`)
      continue
    }
    console.log(`${entry.name}: passed, rc=0`)
    continue
  }
  const first = error === null ? "no refusal" : error.split("\n")[0]
  if (error === null || !first.startsWith(`BLOCKED (${entry.wall}): `)) {
    misses.push(`${entry.name}: want a ${entry.wall} refusal, got ${first}`)
    continue
  }
  refusals++
  console.log(`${entry.name}: rc=1 ${first}`)
}

const rows = readFileSync("/out/guard.log", "utf8")
  .split("\n")
  .filter((line) => line !== "")
  .map((line) => JSON.parse(line) as { wall: string })
const expectedWalls = cases.filter((entry) => entry.wall !== null).map((entry) => entry.wall)
if (
  rows.length !== expectedWalls.length ||
  rows.some((row, index) => row.wall !== expectedWalls[index])
) {
  misses.push(`the guard log holds ${rows.length} rows for ${refusals} refusals`)
}
for (const name of [
  "/sandbox/ws/inside-container.txt",
  "/out/inside-container.txt",
  "/sandbox/ws/inside-container-append.txt",
  "/out/inside-container-heredoc.txt",
  "/sandbox/ws/cd-inside.txt",
  "/sandbox/ws/inline-container.txt",
  "/sandbox/ws/eval-container.txt",
  "/sandbox/ws/env-container.txt",
  "/sandbox/ws/env-u-container.txt",
  "/sandbox/ws/env-bare-container.txt",
  "/sandbox/ws/env-i-container.txt",
  "/sandbox/ws/env-unset-container.txt",
  "/sandbox/ws/builtin-eval-container.txt",
  "/sandbox/ws/shell-o-container.txt",
  "/sandbox/ws/shell-ce-container.txt",
  "/sandbox/ws/shell-sh-e-container.txt",
  "/sandbox/ws/shell-dd-container.txt",
]) {
  if (!existsSync(name)) misses.push("the passing write is missing: " + name)
}
if (misses.length > 0) {
  for (const miss of misses) console.error("container redirect: " + miss)
  process.exit(1)
}
console.log(`container redirect: ${cases.length - refusals} pass, ${refusals} refusals, each logged`)
