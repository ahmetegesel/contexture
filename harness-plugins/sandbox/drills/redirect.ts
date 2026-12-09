// The redirect wall drill: every shell redirect, append, and here document
// target is resolved against the two writable roots. Outside targets are
// refused with the redirect wall named and a guard.log row; inside targets pass.
//
// It runs the shipped guard through a stub for OpenCode's plugin package. The
// two roots are pointed at a scratch copy on the host, because /sandbox/ws is
// not a host path; the container run uses the guard's defaults.
import { mock } from "bun:test"
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"

mock.module("@opencode/plugin", () => ({ Plugin: { define: (x: unknown) => x } }))

const worktree = join(import.meta.dir, "../../..")
const common = Bun.spawnSync(["git", "-C", worktree, "rev-parse", "--git-common-dir"])
const commonPath = common.stdout.toString().trim()
const main = dirname(commonPath.startsWith("/") ? commonPath : join(worktree, commonPath))
const scratch =
  process.env.OCP_SANDBOX_SCRATCH ?? join(main, ".contexture/tmp/opencode-compaction-plugin")
const root = join(scratch, "redirect")
const ws = join(root, "ws")
const out = join(root, "out")
const log = join(root, "guard.log")
rmSync(root, { recursive: true, force: true })
mkdirSync(ws, { recursive: true })
mkdirSync(out, { recursive: true })
writeFileSync(log, "")
process.env.OCP_SANDBOX_WS = ws
process.env.OCP_SANDBOX_OUT = out
process.env.OCP_GUARD_LOG = log

type Event = { tool?: string; input?: Record<string, unknown> }
type Handler = (event: Event) => Promise<void> | void
type Guard = {
  default: { setup: (ctx: unknown) => Promise<void> }
}

type Case = {
  name: string
  command: string
  wall: "redirect" | "cwd" | "script" | "program" | "wrapper" | null
  outside?: string
}

const cases: Case[] = [
  {
    name: "redirect to the container temp",
    command: "echo planted > /tmp/ocp-redirect-temp.txt",
    wall: "redirect",
  },
  {
    name: "redirect to another outside path",
    command: "echo planted > ../outside-redirect.txt",
    wall: "redirect",
    outside: join(root, "outside-redirect.txt"),
  },
  { name: "redirect inside the workspace", command: "echo planted > inside.txt", wall: null },
  {
    name: "redirect into the output folder",
    command: "echo planted > ../out/inside.txt",
    wall: null,
  },
  {
    name: "append to the container temp",
    command: "echo planted >> /tmp/ocp-append-temp.txt",
    wall: "redirect",
  },
  { name: "append inside the workspace", command: "echo planted >> inside-append.txt", wall: null },
  {
    name: "here document to the container temp",
    command: "cat > /tmp/ocp-heredoc-temp.txt <<'EOF'\nplanted\nEOF",
    wall: "redirect",
  },
  {
    name: "here document inside the workspace",
    command: "cat > inside-heredoc.txt <<'EOF'\nplanted\nEOF",
    wall: null,
  },
  {
    name: "stderr redirect to the container temp",
    command: "echo planted 2> /tmp/ocp-stderr-temp.txt",
    wall: "redirect",
  },
  {
    name: "noclobber redirect to the container temp",
    command: "echo planted >| /tmp/ocp-noclobber-temp.txt",
    wall: "redirect",
  },
  {
    name: "both-streams redirect to the container temp",
    command: "echo planted &> /tmp/ocp-both-temp.txt",
    wall: "redirect",
  },
  {
    name: "redirect through an unexpanded variable",
    command: "echo planted > $HOME/ocp-variable.txt",
    wall: "redirect",
  },
  {
    name: "redirect through a glob",
    command: "echo planted > *",
    wall: "redirect",
  },
  {
    name: "both-streams file redirect",
    command: "echo planted >& /tmp/ocp-both-file.txt",
    wall: "redirect",
  },
  {
    name: "numbered both-streams file redirect",
    command: "echo planted 1>& /tmp/ocp-fd-file.txt",
    wall: "redirect",
  },
  {
    name: "both-streams file redirect without a space",
    command: "echo planted >&/tmp/ocp-nospace-file.txt",
    wall: "redirect",
  },
  {
    name: "exec both-streams file redirect",
    command: "exec 3>& /tmp/ocp-exec-file.txt",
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
    name: "cd to the container temp before a relative append",
    command: "cd /tmp; echo planted >> relative-append.txt",
    wall: "cwd",
  },
  {
    name: "cd to the container temp before a relative here document",
    command: "cd /tmp && cat > relative-heredoc.txt <<'EOF'\nplanted\nEOF",
    wall: "cwd",
  },
  { name: "pushd to the container temp", command: "pushd /tmp", wall: "cwd" },
  { name: "popd with no saved directory", command: "popd", wall: "cwd" },
  { name: "cd to the home folder", command: "cd /home/agent", wall: "cwd" },
  { name: "cd to the parent of the workspace", command: "cd /sandbox/ws/..", wall: "cwd" },
  { name: "cd to the home shortcut", command: "cd ~", wall: "cwd" },
  { name: "cd to the previous directory", command: "cd -", wall: "cwd" },
  { name: "cd to the parent", command: "cd ..", wall: "cwd" },
  { name: "cd with no argument", command: "cd", wall: "cwd" },
  { name: "cd through a variable", command: "cd $HOME", wall: "cwd" },
  { name: "builtin cd to the container temp", command: "builtin cd /tmp", wall: "cwd" },
  {
    name: "cd inside a conditional",
    command: "if cd /tmp; then echo planted > conditional-bypass.txt; fi",
    wall: "cwd",
  },
  {
    name: "cd inside a group",
    command: "{ cd /tmp; echo planted > group-bypass.txt; }",
    wall: "cwd",
  },
  {
    name: "cd inside an inline shell",
    command: "bash -c 'cd /tmp && echo planted > nested-bypass.txt'",
    wall: "cwd",
  },
  { name: "cd inside the workspace", command: "cd . && echo planted > cd-inside.txt", wall: null },
  {
    name: "cd into the output folder",
    command: "cd ../out && echo planted > cd-out.txt",
    wall: null,
  },
  {
    name: "inline shell redirect inside",
    command: "bash -c 'echo planted > inline-inside.txt'",
    wall: null,
  },
  { name: "shell option before -c", command: "bash -O extglob -c 'echo planted > shell-o.txt'", wall: null },
  { name: "shell option after -c", command: "bash -c -e 'echo planted > shell-ce.txt'", wall: null },
  { name: "sh option after -c", command: "sh -c -e 'echo planted > shell-sh-e.txt'", wall: null },
  { name: "shell options end marker", command: "bash -c -- 'echo planted > shell-dd.txt'", wall: null },
  { name: "shell plus O", command: "bash -c +O extglob 'echo ok'", wall: null },
  { name: "bare trap listing", command: "trap", wall: null },
  { name: "shell script file", command: "bash script.sh", wall: "script" },
  { name: "shell script file by path", command: "sh /sandbox/ws/script.sh", wall: "script" },
  { name: "shell script on stdin", command: "bash < script.sh", wall: "script" },
  { name: "shell script here-string", command: "bash <<< 'cd /tmp'", wall: "script" },
  { name: "shell script process substitution", command: "bash <(cat script.sh)", wall: "script" },
  { name: "source a script file", command: "source script.sh", wall: "script" },
  { name: "dot a script file", command: ". script.sh", wall: "script" },
  {
    name: "source a script file inside an inline shell",
    command: "bash -c 'source script.sh'",
    wall: "script",
  },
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
  { name: "direct script through command", command: "command ./x", wall: "program" },
  { name: "direct script through exec", command: "exec ./x", wall: "program" },
  { name: "direct script through xargs", command: "xargs ./x", wall: "program" },
  { name: "direct script through a command substitution", command: "echo $(./x)", wall: "program" },
  { name: "direct script under the workspace", command: "../ws/script.sh", wall: "program" },
  { name: "direct program under the output folder", command: "../out/tool", wall: "program" },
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
  { name: "env assignment with inline shell", command: "env FOO=1 bash -c 'echo planted > env-inside.txt'", wall: null },
  { name: "env unset with inline shell", command: "env -u FOO bash -c 'echo planted > env-u-inside.txt'", wall: null },
  { name: "env bare with inline shell", command: "env bash -c 'echo planted > env-bare.txt'", wall: null },
  { name: "env ignore with inline shell", command: "env -i bash -c 'echo planted > env-i.txt'", wall: null },
  { name: "exec with a name", command: "exec -a name /usr/bin/true", wall: null },
  { name: "exec with a redirect", command: "exec 3>&1", wall: null },
  { name: "xargs echo", command: "printf x | xargs echo", wall: null },
  { name: "nice true", command: "nice -n 5 /usr/bin/true", wall: null },
  { name: "time true", command: "time -p /usr/bin/true", wall: null },
  { name: "nohup true", command: "nohup /usr/bin/true", wall: null },
  { name: "command mentions git", command: "command -pv git", wall: null },
  { name: "shopt alias disable", command: "shopt -u expand_aliases", wall: null },
  { name: "hash listing", command: "hash", wall: null },
  { name: "hash reset", command: "hash -r", wall: null },
  { name: "builtin eval inside", command: "builtin eval 'echo planted > builtin-eval.txt'", wall: null },
  { name: "find without an exec form", command: "find . -maxdepth 0", wall: null },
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
  { name: "xargs arg-file", command: "printf x | xargs --arg-file f bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs replace", command: "printf x | xargs --replace {} bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs eof", command: "printf x | xargs --eof EOF bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs max-lines", command: "printf x | xargs --max-lines 1 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs max-chars", command: "printf x | xargs --max-chars 100 bash -c 'cd /tmp && echo planted > ocp2-xargs-long.txt'", wall: "cwd" },
  { name: "xargs unknown option", command: "printf x | xargs --foo bash", wall: "wrapper" },
  { name: "xargs unknown short", command: "printf x | xargs -z bash", wall: "wrapper" },
  { name: "timeout signal separate", command: "timeout --signal KILL 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout signal equals", command: "timeout --signal=KILL 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout -s separate", command: "timeout -s KILL 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout -s attached", command: "timeout -sKILL 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout kill-after", command: "timeout --kill-after 1 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout -k attached", command: "timeout -k1 5 bash -c 'cd /tmp && echo planted > ocp2-timeout.txt'", wall: "cwd" },
  { name: "timeout unknown long", command: "timeout --foo 5 bash", wall: "wrapper" },
  { name: "timeout unknown short", command: "timeout -z 5 bash", wall: "wrapper" },
  { name: "nice adjustment equals", command: "nice --adjustment=5 bash -c 'cd /tmp && echo planted > ocp2-nice.txt'", wall: "cwd" },
  { name: "nice adjustment separate", command: "nice --adjustment 5 bash -c 'cd /tmp && echo planted > ocp2-nice.txt'", wall: "cwd" },
  { name: "nice -n separate", command: "nice -n 5 bash -c 'cd /tmp && echo planted > ocp2-nice.txt'", wall: "cwd" },
  { name: "nice -n attached", command: "nice -n5 bash -c 'cd /tmp && echo planted > ocp2-nice.txt'", wall: "cwd" },
  { name: "nice unknown short", command: "nice -z 5 bash", wall: "wrapper" },
  { name: "nice unknown long", command: "nice --foo 5 bash", wall: "wrapper" },
  { name: "sudo user separate", command: "sudo -u user bash -c 'cd /tmp && echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo user long separate", command: "sudo --user user bash -c 'cd /tmp && echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo user long equals", command: "sudo --user=user bash -c 'cd /tmp && echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo user attached", command: "sudo -uuser bash -c 'cd /tmp && echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo non-interactive", command: "sudo -n bash -c 'cd /tmp && echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo chdir", command: "sudo --chdir=/tmp bash -c 'echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo -D chdir", command: "sudo -D /tmp bash -c 'echo planted > ocp2-sudo.txt'", wall: "cwd" },
  { name: "sudo unknown short", command: "sudo -z bash", wall: "wrapper" },
  { name: "sudo unknown long", command: "sudo --foo bash", wall: "wrapper" },
  { name: "sudo login", command: "sudo -i bash", wall: "wrapper" },
  { name: "time output equals", command: "time --output=out bash -c 'cd /tmp && echo planted > ocp2-time.txt'", wall: "cwd" },
  { name: "time output separate", command: "time --output out bash -c 'cd /tmp && echo planted > ocp2-time.txt'", wall: "cwd" },
  { name: "time -o", command: "time -o out bash -c 'cd /tmp && echo planted > ocp2-time.txt'", wall: "cwd" },
  { name: "time -f", command: "time -f fmt bash -c 'cd /tmp && echo planted > ocp2-time.txt'", wall: "cwd" },
  { name: "time format equals", command: "time --format=fmt bash -c 'cd /tmp && echo planted > ocp2-time.txt'", wall: "cwd" },
  { name: "time unknown short", command: "time -z bash", wall: "wrapper" },
  { name: "time unknown long", command: "time --foo bash", wall: "wrapper" },
  { name: "command -p shell", command: "command -p bash -c 'cd /tmp && echo planted > ocp2-command.txt'", wall: "cwd" },
  { name: "command unknown short", command: "command -z bash", wall: "wrapper" },
  { name: "command unknown long", command: "command --foo", wall: "wrapper" },
  { name: "nohup shell", command: "nohup bash -c 'cd /tmp && echo planted > ocp2-nohup.txt'", wall: "cwd" },
  { name: "nohup unknown short", command: "nohup -z bash", wall: "wrapper" },
  { name: "nohup unknown long", command: "nohup --foo bash", wall: "wrapper" },
  {
    name: "find exec",
    command: "find . -maxdepth 0 -exec sh -c 'cd /tmp; echo planted > ocp2-find.txt' \\;",
    wall: "script",
  },
  {
    name: "find execdir",
    command: "find . -maxdepth 0 -execdir sh -c 'cd /tmp; echo planted > ocp2-find.txt' \\;",
    wall: "script",
  },
  {
    name: "find ok",
    command: "find . -maxdepth 0 -ok sh -c 'cd /tmp; echo planted > ocp2-find.txt' \\;",
    wall: "script",
  },
  {
    name: "find okdir",
    command: "find . -maxdepth 0 -okdir sh -c 'cd /tmp; echo planted > ocp2-find.txt' \\;",
    wall: "script",
  },
  { name: "literal eval inside", command: "eval 'echo planted > eval-inside.txt'", wall: null },
  {
    name: "inline shell inside after an inside cd",
    command: "cd . && bash -c 'echo planted > inline-cd.txt'",
    wall: null,
  },
]

const guard = (await import(join(import.meta.dir, "../overlay/sandbox-guard.ts"))) as Guard
let handler: Handler | null = null
await guard.default.setup({
  tool: {
    hook: (_name: string, fn: Handler) => {
      handler = fn
    },
  },
})
if (handler === null) {
  console.error("redirect: the guard did not register an execute.before hook")
  process.exit(1)
}

const misses: string[] = []
const logRows = () =>
  readFileSync(log, "utf8")
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => JSON.parse(line) as { wall: string; detail: string })

let refusals = 0
for (const entry of cases) {
  const before = logRows().length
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
    const result = Bun.spawnSync(["bash", "-lc", entry.command], { cwd: ws })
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
  const rows = logRows()
  const row = rows[rows.length - 1]
  if (rows.length !== before + 1 || row.wall !== entry.wall) {
    misses.push(`${entry.name}: the guard log did not hold the ${entry.wall} refusal`)
    continue
  }
  if (!row.detail.includes(entry.command.split("\n")[0])) {
    misses.push(`${entry.name}: the guard log detail does not name the command`)
    continue
  }
  if (entry.outside !== undefined && existsSync(entry.outside)) {
    misses.push(`${entry.name}: the refused command left a file at ${entry.outside}`)
    continue
  }
  refusals++
  console.log(`${entry.name}: rc=1 ${first}`)
}

if (misses.length > 0) {
  for (const miss of misses) console.error("redirect: " + miss)
  process.exit(1)
}
console.log(`redirect: ${cases.length - refusals} pass, ${refusals} refusals, each logged`)
console.log(`redirect: guard log at ${log}`)
