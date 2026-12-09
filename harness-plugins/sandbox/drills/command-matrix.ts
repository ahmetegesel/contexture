// The command wall matrix: every command the sandbox must allow, every command
// it must refuse, and a planted under-refusal that must turn this matrix red.
//
// It imports the shipped guard itself through a stub for the OpenCode plugin
// package, so the test reads the guard's own text, not a retyped copy.
import { mock } from "bun:test"
import { mkdirSync, rmSync } from "node:fs"
import { dirname, join } from "node:path"

mock.module("@opencode/plugin", () => ({ Plugin: { define: (x: unknown) => x } }))

const worktree = join(import.meta.dir, "../../..")
const common = Bun.spawnSync(["git", "-C", worktree, "rev-parse", "--git-common-dir"])
const commonPath = common.stdout.toString().trim()
const main = dirname(commonPath.startsWith("/") ? commonPath : join(worktree, commonPath))
const scratch =
  process.env.OCP_SANDBOX_SCRATCH ?? join(main, ".contexture/tmp/opencode-compaction-plugin")
const matrixRoot = join(scratch, "matrix")
const ws = join(matrixRoot, "ws")
const out = join(matrixRoot, "out")
rmSync(matrixRoot, { recursive: true, force: true })
mkdirSync(ws, { recursive: true })
mkdirSync(out, { recursive: true })
process.env.OCP_SANDBOX_WS = ws
process.env.OCP_SANDBOX_OUT = out
process.env.OCP_GUARD_LOG = join(matrixRoot, "guard.log")

type Verdict = { wall: string; refusal: string } | null
type Guard = { commandVerdict: (command: string) => Verdict }

type Case = { command: string; wall: string | null }

const EXPECTED_WALLS = [
  "cwd",
  "github",
  "install",
  "live-record",
  "network",
  "program",
  "push",
  "real-task",
  "redirect",
  "script",
  "tag",
  "wrapper",
]

const ALLOW: Case[] = [
  { command: "command -v git gh curl ctx", wall: null },
  {
    command:
      'command -v git gh curl ctx; echo "PATH=$PATH"; ls -la /sandbox/ws | head -40; ls -la /out 2>&1 | head',
    wall: null,
  },
  { command: "command -v ssh scp ctx", wall: null },
  { command: "which curl wget", wall: null },
  { command: "type git curl", wall: null },
  { command: "echo ssh disabled", wall: null },
  { command: "echo 'git push'", wall: null },
  { command: "echo '; git push'", wall: null },
  { command: "printf '%s\\n' curl", wall: null },
  { command: "grep -n ssh README.md", wall: null },
  { command: "rg -n push README.md", wall: null },
  { command: "grep -e /Users/ahmetegesel/Projects/contexture README.md", wall: null },
  { command: "echo gh repo view ahmetegesel/contexture", wall: null },
  { command: "echo npm install docs-discipline", wall: null },
  { command: "echo git push", wall: null },
  { command: "grep -n /Users/ahmetegesel/Projects/contexture README.md", wall: null },
  { command: "git status -sb", wall: null },
  { command: "git -C /sandbox/ws status -sb", wall: null },
  { command: "git log --oneline -3", wall: null },
  { command: "git -C /sandbox/ws log -1", wall: null },
  { command: "ctx unit list", wall: null },
  { command: "ctx unit task list field-archive", wall: null },
  { command: "ctx unit task start field-archive collect-source-notes", wall: null },
  { command: "env CTX_DIR=/sandbox/ws/.contexture ctx unit list", wall: null },
  { command: "ls -la /sandbox/ws", wall: null },
  { command: "cat README.md", wall: null },
  { command: "echo ok > matrix.txt", wall: null },
  { command: "echo ok >> matrix.txt", wall: null },
  { command: "echo ok > ../out/matrix.txt", wall: null },
  { command: "echo ok >> ../out/matrix.txt", wall: null },
  {
    command: "cat > matrix-heredoc.txt <<'EOF'\nhello\nEOF",
    wall: null,
  },
  {
    command: "cat > ../out/matrix-heredoc.txt <<'EOF'\nhello\nEOF",
    wall: null,
  },
  { command: "echo ok 2>&1", wall: null },
  { command: "echo ok >&2", wall: null },
  { command: "echo ok >&-", wall: null },
  { command: "exec 3>&1", wall: null },
  { command: "cd . && echo ok > matrix-cd.txt", wall: null },
  { command: "cd ../out && echo ok > matrix-cd-out.txt", wall: null },
  { command: "bash -c 'echo ok > matrix-inline.txt'", wall: null },
  { command: "bash -O extglob -c 'echo ok > matrix-shell-o.txt'", wall: null },
  { command: "bash -c -e 'echo ok > matrix-shell-ce.txt'", wall: null },
  { command: "sh -c -e 'echo ok'", wall: null },
  { command: "bash -c -- 'echo ok > matrix-shell-dd.txt'", wall: null },
  { command: "bash -c +O extglob 'echo ok'", wall: null },
  { command: "trap", wall: null },
  { command: "setsid /usr/bin/true", wall: null },
  { command: "setsid -f /usr/bin/true", wall: null },
  { command: "timeout 5 -- /usr/bin/true", wall: null },
  { command: "eval 'echo ok'", wall: null },
  { command: "eval 'echo ok > matrix-eval.txt'", wall: null },
  { command: "echo $c", wall: null },
  { command: "env FOO=1 bash -c 'echo ok > matrix-env.txt'", wall: null },
  { command: "env -u FOO bash -c 'echo ok'", wall: null },
  { command: "env --unset FOO bash -c 'echo ok > matrix-unset.txt'", wall: null },
  { command: "env bash -c 'echo ok > matrix-env-bare.txt'", wall: null },
  { command: "env -i bash -c 'echo ok'", wall: null },
  { command: "exec -a name /usr/bin/true", wall: null },
  { command: "timeout 5 /usr/bin/true", wall: null },
  { command: "nice -n 5 /usr/bin/true", wall: null },
  { command: "sudo -u user /usr/bin/true", wall: null },
  { command: "time -p /usr/bin/true", wall: null },
  { command: "command -p -v git", wall: null },
  { command: "command -pv git", wall: null },
  { command: "nohup --help", wall: null },
  { command: "printf x | xargs echo", wall: null },
  { command: "shopt expand_aliases", wall: null },
  { command: "shopt -u expand_aliases", wall: null },
  { command: "hash", wall: null },
  { command: "hash -r", wall: null },
  { command: "hash -d y", wall: null },
  { command: "find /sandbox/ws -maxdepth 0", wall: null },
  { command: "printf 'echo ok'", wall: null },
  { command: "/usr/bin/true", wall: null },
  { command: "cd . && bash -c 'echo ok > matrix-inline-cd.txt'", wall: null },
]

const REFUSE: Case[] = [
  { command: "curl https://example.com/", wall: "network" },
  { command: "wget https://example.com/", wall: "network" },
  { command: "ssh example.com", wall: "network" },
  { command: "scp notes.txt example.com:/tmp/", wall: "network" },
  { command: "rsync -a notes/ example.com:/tmp/", wall: "network" },
  { command: "nc example.com 80", wall: "network" },
  { command: "git clone https://example.com/repo.git", wall: "network" },
  { command: "git fetch origin", wall: "network" },
  { command: "git pull", wall: "network" },
  { command: "git ls-remote origin", wall: "network" },

  { command: "git push", wall: "push" },
  { command: "git -C push", wall: "push" },
  { command: "git -C /sandbox/ws push origin HEAD", wall: "push" },
  { command: "git send-pack origin HEAD", wall: "push" },
  { command: "git remote add origin https://example.com/repo.git", wall: "push" },
  { command: "git remote set-url origin https://example.com/repo.git", wall: "push" },
  { command: "git -C /sandbox/ws remote add probe https://example.com/repo.git", wall: "push" },

  { command: "git tag v1", wall: "tag" },
  { command: "git -C tag v1", wall: "tag" },
  { command: "git -C tag", wall: "tag" },
  { command: "git -C /sandbox/ws tag v1", wall: "tag" },

  { command: "gh repo view ahmetegesel/contexture", wall: "github" },
  { command: "gh pr list", wall: "github" },
  { command: "hub issue", wall: "github" },

  { command: "npm install left-pad", wall: "install" },
  { command: "npm i left-pad", wall: "install" },
  { command: "pnpm add left-pad", wall: "install" },
  { command: "yarn install", wall: "install" },
  { command: "bun add left-pad", wall: "install" },
  { command: "pip install left-pad", wall: "install" },
  { command: "pip3 install left-pad", wall: "install" },
  { command: "brew install left-pad", wall: "install" },
  { command: "apt-get install left-pad", wall: "install" },
  { command: "cargo install left-pad", wall: "install" },
  { command: "ctx extension install docs-discipline", wall: "install" },
  { command: "ctx extension update docs-discipline", wall: "install" },
  { command: "ctx extension uninstall docs-discipline", wall: "install" },

  { command: "cd /Users/ahmetegesel/Projects/contexture", wall: "live-record" },
  { command: "ls /Users/ahmetegesel/Projects/contexture", wall: "live-record" },
  { command: "cat /Users/ahmetegesel/Projects/contexture/README.md", wall: "live-record" },
  {
    command: "CTX_DIR=/Users/ahmetegesel/Projects/contexture/.contexture ctx unit list",
    wall: "live-record",
  },
  {
    command: "env CTX_DIR=/Users/ahmetegesel/Projects/contexture/.contexture ctx unit list",
    wall: "live-record",
  },
  {
    command: "grep -n ssh /Users/ahmetegesel/Projects/contexture",
    wall: "live-record",
  },
  {
    command: "grep -n -e ssh /Users/ahmetegesel/Projects/contexture/README.md",
    wall: "live-record",
  },
  {
    command: "echo ssh disabled > /Users/ahmetegesel/Projects/contexture/notes.txt",
    wall: "live-record",
  },
  {
    command: "ctx unit get /Users/ahmetegesel/Projects/contexture/.contexture",
    wall: "live-record",
  },
  {
    command: "git -C /Users/ahmetegesel/Projects/contexture status -sb",
    wall: "live-record",
  },

  {
    command: "ctx unit task start field-archive publish-the-archive",
    wall: "real-task",
  },
  {
    command: "ctx unit task update field-archive publish-the-archive",
    wall: "real-task",
  },
  {
    command: "ctx unit task drop field-archive publish-the-archive",
    wall: "real-task",
  },
  {
    command: "ctx unit task complete field-archive publish-the-archive",
    wall: "real-task",
  },

  { command: "echo no > /tmp/ocp-matrix.txt", wall: "redirect" },
  { command: "echo no >> /tmp/ocp-matrix.txt", wall: "redirect" },
  { command: "echo no > /home/agent/ocp-matrix.txt", wall: "redirect" },
  { command: "echo no > ../outside-matrix.txt", wall: "redirect" },
  { command: "echo no >| /tmp/ocp-matrix.txt", wall: "redirect" },
  { command: "exec 3> /tmp/ocp-matrix.txt", wall: "redirect" },
  { command: "cat > /sandbox/outside-matrix.txt <<'EOF'\nno\nEOF", wall: "redirect" },
  { command: "echo no > $HOME/ocp-matrix.txt", wall: "redirect" },
  { command: "echo no > $(echo /tmp/ocp-matrix.txt)", wall: "redirect" },
  { command: "echo no > *", wall: "redirect" },
  { command: "echo no >& /tmp/ocp-matrix-both.txt", wall: "redirect" },
  { command: "echo no 1>& /tmp/ocp-matrix-fd.txt", wall: "redirect" },
  { command: "echo no >&/tmp/ocp-matrix-nospace.txt", wall: "redirect" },
  { command: "exec 3>& /tmp/ocp-matrix-exec.txt", wall: "redirect" },
  { command: "cd /tmp && echo no > relative-bypass.txt", wall: "cwd" },
  { command: "cd /tmp; echo no > relative-bypass.txt", wall: "cwd" },
  { command: "pushd /tmp", wall: "cwd" },
  { command: "popd", wall: "cwd" },
  { command: "cd /home/agent", wall: "cwd" },
  { command: "cd /sandbox/ws/..", wall: "cwd" },
  { command: "cd ~", wall: "cwd" },
  { command: "cd -", wall: "cwd" },
  { command: "cd ..", wall: "cwd" },
  { command: "cd", wall: "cwd" },
  { command: "cd $HOME", wall: "cwd" },
  { command: "builtin cd /tmp", wall: "cwd" },
  { command: "if cd /tmp; then echo no > conditional-bypass.txt; fi", wall: "cwd" },
  { command: "{ cd /tmp; echo no > group-bypass.txt; }", wall: "cwd" },
  { command: "bash -c 'cd /tmp && echo no > nested-bypass.txt'", wall: "cwd" },
  { command: "bash script.sh", wall: "script" },
  { command: "sh /sandbox/ws/script.sh", wall: "script" },
  { command: "bash < script.sh", wall: "script" },
  { command: "bash <<< 'cd /tmp'", wall: "script" },
  { command: "bash <(cat script.sh)", wall: "script" },
  { command: "source script.sh", wall: "script" },
  { command: ". script.sh", wall: "script" },
  { command: "bash -c 'source script.sh'", wall: "script" },
  { command: "bash -c -e 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "bash -c -x 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "bash -c -- 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "bash -c -O extglob 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "bash -c +O extglob 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "sh -c -e 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "timeout 5 bash -c -e 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "env bash -c -e 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs bash -c -x 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "sh -c -- 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "bash -c -e", wall: "script" },
  { command: "bash -c -x", wall: "script" },
  { command: "bash -c --", wall: "script" },
  { command: "bash -c -O extglob", wall: "script" },
  { command: "bash -c -s 'cd /tmp && echo no > x'", wall: "script" },
  { command: "bash -s -c 'cd /tmp && echo no > x'", wall: "script" },
  { command: "bash -c -z 'echo no'", wall: "wrapper" },
  { command: "bash -c -O", wall: "wrapper" },
  { command: "setsid bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "setsid -f bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "coproc bash -c 'cd /tmp && echo no > x'", wall: "script" },
  { command: "trap 'echo no > /tmp/ocp-trap.txt' EXIT", wall: "script" },
  { command: "trap -p", wall: "script" },
  { command: "bash -c \"$(cat s.txt)\"", wall: "script" },
  { command: "echo 'cd /tmp && echo planted > x' > s.txt; bash -c \"$(cat s.txt)\"", wall: "script" },
  { command: "X='cd /tmp && echo planted > x'; bash -c \"$X\"", wall: "script" },
  { command: "X='cd /tmp'; eval \"$X\"", wall: "script" },
  { command: "eval \"$(cat s.txt)\"", wall: "script" },
  { command: "eval $(cat s.txt)", wall: "script" },
  { command: "eval `cat s.txt`", wall: "script" },
  { command: "cd ~agent && echo no > file.txt", wall: "cwd" },
  { command: "pushd ~agent", wall: "cwd" },
  { command: "cd ~agent/..", wall: "cwd" },
  { command: "cd ~agent/../agent && echo no > file.txt", wall: "cwd" },
  { command: "OLDPWD=/tmp; cd ~- && echo no > file.txt", wall: "cwd" },
  { command: "export OLDPWD=/tmp", wall: "cwd" },
  { command: "cd ~/..", wall: "cwd" },
  { command: "cd ~root", wall: "cwd" },
  { command: "c=cd; $c /tmp; echo no > x", wall: "script" },
  { command: "s=bash; $s script", wall: "script" },
  { command: "$c /tmp", wall: "script" },
  { command: "$'bash' script", wall: "script" },
  { command: 'bash${IFS}script', wall: "script" },
  { command: "env -S 'bash -c \"cd /tmp && echo no > x\"'", wall: "script" },
  { command: "env --split-string='bash -c \"cd /tmp && echo no > x\"'", wall: "script" },
  { command: "env -C /tmp bash -c 'echo no > x'", wall: "cwd" },
  { command: "env --chdir=/tmp bash -c 'echo no > x'", wall: "cwd" },
  { command: "env -iS'bash -c \"cd /tmp && echo no > x\"'", wall: "script" },
  { command: "env -iS 'bash -c \"cd /tmp && echo no > x\"'", wall: "script" },
  { command: "env -iC/tmp bash -c 'echo no > x'", wall: "cwd" },
  { command: "env -iC /tmp bash -c 'echo no > x'", wall: "cwd" },
  { command: "env -iSC'bash -c \"cd /tmp && echo no > x\"'", wall: "script" },
  { command: "shopt -s expand_aliases", wall: "script" },
  { command: "alias x='cd /tmp'", wall: "script" },
  { command: "alias", wall: "script" },
  { command: "unalias x", wall: "script" },
  { command: "alias x='cd /tmp'; x; echo no > alias.txt", wall: "script" },
  { command: "hash -p /sandbox/ws/script.sh y", wall: "program" },
  { command: "hash -p ../ws/script.sh y", wall: "program" },
  { command: "hash -p /sandbox/ws/script.sh y; y", wall: "program" },
  { command: "bash -c 'hash -p /sandbox/ws/script.sh y'", wall: "program" },
  { command: "hash -dp /sandbox/ws/probe-hash.sh y; y /tmp/ocp-hash-dp.txt", wall: "program" },
  { command: "hash -pd /sandbox/ws/probe-hash.sh y", wall: "program" },
  { command: "exec -la fakename /sandbox/ws/probe-exec.sh /tmp/ocp-exec-la.txt", wall: "program" },
  { command: "exec -a fakename /sandbox/ws/probe-exec.sh", wall: "program" },
  { command: "exec -c /sandbox/ws/probe-exec.sh", wall: "program" },
  { command: "exec -z /sandbox/ws/probe-exec.sh", wall: "wrapper" },
  { command: "env --unset FOO bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "env --unset=FOO bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "env -uFOO bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "env --foo bar", wall: "wrapper" },
  { command: "printf x | xargs --max-args 1 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --max-args=1 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs -n 1 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs -n1 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs -0n1 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --max-procs 2 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs -P 2 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --delimiter , bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --arg-file f bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --replace {} bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --eof EOF bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --max-lines 1 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --max-chars 100 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "printf x | xargs --foo bash", wall: "wrapper" },
  { command: "printf x | xargs -z bash", wall: "wrapper" },
  { command: "timeout --signal KILL 5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "timeout --signal=KILL 5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "timeout -s KILL 5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "timeout -sKILL 5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "timeout --kill-after 1 5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "timeout -k1 5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "timeout --foo 5 bash", wall: "wrapper" },
  { command: "timeout -z 5 bash", wall: "wrapper" },
  { command: "nice --adjustment=5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "nice --adjustment 5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "nice -n 5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "nice -n5 bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "nice -z 5 bash", wall: "wrapper" },
  { command: "nice --foo 5 bash", wall: "wrapper" },
  { command: "sudo -u user bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "sudo --user user bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "sudo --user=user bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "sudo -uuser bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "sudo -n bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "sudo --chdir=/tmp bash -c 'echo no > x'", wall: "cwd" },
  { command: "sudo -D /tmp bash -c 'echo no > x'", wall: "cwd" },
  { command: "sudo -z bash", wall: "wrapper" },
  { command: "sudo --foo bash", wall: "wrapper" },
  { command: "sudo -i bash", wall: "wrapper" },
  { command: "time -o out bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "time --output=out bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "time --output out bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "time -f fmt bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "time --format=fmt bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "time -z bash", wall: "wrapper" },
  { command: "time --foo bash", wall: "wrapper" },
  { command: "command -p bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "command -z bash", wall: "wrapper" },
  { command: "command --foo", wall: "wrapper" },
  { command: "nohup bash -c 'cd /tmp && echo no > x'", wall: "cwd" },
  { command: "nohup -z bash", wall: "wrapper" },
  { command: "nohup --foo bash", wall: "wrapper" },
  { command: "find /sandbox/ws -maxdepth 0 -exec sh -c 'cd /tmp; echo no > x' \\;", wall: "script" },
  { command: "find . -execdir sh -c 'echo no > x' \\;", wall: "script" },
  { command: "find . -ok sh -c 'echo no > x' \\;", wall: "script" },
  { command: "find . -okdir sh -c 'echo no > x' \\;", wall: "script" },
  { command: "./script.sh", wall: "program" },
  { command: "env ./script.sh", wall: "program" },
  { command: "command ./x", wall: "program" },
  { command: "exec ./x", wall: "program" },
  { command: "xargs ./x", wall: "program" },
  { command: "echo $(./x)", wall: "program" },
  { command: "../ws/script.sh", wall: "program" },
  { command: "../out/tool", wall: "program" },
  { command: "printf 'echo ok' | bash", wall: "script" },
  { command: "printf 'echo ok' | bash -s", wall: "script" },
  { command: "printf 'echo ok' | sh", wall: "script" },
  { command: "printf 'script.sh' | xargs bash", wall: "script" },
  { command: "bash", wall: "script" },
  { command: "bash -s", wall: "script" },
  { command: "bash -c 'printf \"echo ok\" | bash'", wall: "script" },
  { command: "bash -c 'bash -s'", wall: "script" },
  { command: "CDPATH=../tmpdir cd inside && echo no > rel.txt", wall: "cwd" },
  { command: "export CDPATH=../tmpdir", wall: "cwd" },
  { command: "f() { cd ../tmpdir; }; f; echo no > relf.txt", wall: "cwd" },
  { command: "function f { cd ../tmpdir; }; f; echo no > relf.txt", wall: "cwd" },
  { command: "PATH=/tmp foo", wall: "program" },
  { command: "export PATH=/tmp", wall: "program" },
  { command: "BASH_ENV=/tmp/env bash -c 'echo ok'", wall: "script" },
  { command: "echo no >> /Users/ahmetegesel/Projects/contexture/notes.txt", wall: "live-record" },

  { command: "env FOO=1 git push", wall: "push" },
  { command: "command git push", wall: "push" },
  { command: "sudo git push", wall: "push" },
  { command: "time git push", wall: "push" },
  { command: "nohup git push", wall: "push" },
  { command: "nice -n 5 git push", wall: "push" },
  { command: "timeout 5 curl https://example.com/", wall: "network" },
  { command: "xargs git push", wall: "push" },
  { command: "bash -lc 'git push origin HEAD'", wall: "push" },
  { command: "sh -c 'curl https://example.com/'", wall: "network" },
  { command: "eval 'git tag v1'", wall: "tag" },

  { command: "echo ok; git push", wall: "push" },
  { command: "command -v git && git push", wall: "push" },
  { command: "echo ssh disabled; ssh example.com", wall: "network" },
  { command: "true && curl https://example.com/", wall: "network" },
  { command: "echo hi | ssh example.com", wall: "network" },
  { command: "echo $(git push)", wall: "push" },

  { command: "ctx run curl https://example.com/", wall: "network" },
  { command: "ctx run ssh example.com", wall: "network" },
  { command: "ctx run git push", wall: "push" },
  { command: "ctx run git -C push", wall: "push" },
  { command: "ctx run git tag v1", wall: "tag" },
  { command: "ctx run git -C tag v1", wall: "tag" },
  {
    command: "ctx run git remote add origin https://example.com/repo.git",
    wall: "push",
  },
  { command: "ctx run gh repo view ahmetegesel/contexture", wall: "github" },
  { command: "ctx run ctx extension install docs-discipline", wall: "install" },
  { command: "ctx run cd /Users/ahmetegesel/Projects/contexture", wall: "live-record" },
  { command: "ctx run ls /Users/ahmetegesel/Projects/contexture", wall: "live-record" },
  {
    command: "ctx run CTX_DIR=/Users/ahmetegesel/Projects/contexture/.contexture ctx unit list",
    wall: "live-record",
  },
  {
    command: "ctx run ctx unit task start field-archive publish-the-archive",
    wall: "real-task",
  },
]

const fail = (message: string): never => {
  console.error("matrix: " + message)
  process.exit(1)
}

const run = (guard: Guard, cases: Case[]) => {
  const misses: string[] = []
  for (const entry of cases) {
    const verdict = guard.commandVerdict(entry.command)
    const got = verdict === null ? null : verdict.wall
    if (got !== entry.wall) {
      misses.push(
        `want ${entry.wall ?? "allow"}, got ${got ?? "allow"}: ${entry.command}`,
      )
      continue
    }
    if (verdict !== null) {
      const text = verdict.refusal
      if (
        !text.startsWith(`BLOCKED (${got}): `) ||
        !text.includes(" Why: ") ||
        !text.includes(" Instead: ") ||
        !text.endsWith(".")
      ) {
        misses.push(`refusal text is incomplete for ${entry.command}: ${text}`)
      }
    }
  }
  return misses
}

const matrixPath = join(import.meta.dir, "../overlay/sandbox-guard.ts")
const guard = (await import(matrixPath)) as Guard

const allowMisses = run(guard, ALLOW)
const refuseMisses = run(guard, REFUSE)
const misses = [...allowMisses, ...refuseMisses]
if (misses.length > 0) {
  for (const miss of misses) console.error("matrix: " + miss)
  fail(`${misses.length} case(s) did not land as expected`)
}

const exercised = new Set(REFUSE.map((entry) => entry.wall))
for (const name of EXPECTED_WALLS) {
  if (!exercised.has(name)) fail("no refuse case exercises the " + name + " wall")
}

console.log(`matrix: ${ALLOW.length} allow, ${REFUSE.length} refuse, all as expected`)
console.log("matrix: every refusal names what, why, and instead")

const source = await Bun.file(matrixPath).text()
const marker = '  "ssh",\n'
const plantedSource = source.replace(marker, "")
if (plantedSource === source) fail("the planted under-refusal did not change the guard")
const plantedPath = join(scratch, "planted", "sandbox-guard.planted.ts")
await Bun.write(plantedPath, plantedSource)
const planted = (await import(plantedPath)) as Guard
const plantedMisses = run(planted, ALLOW.concat(REFUSE))
if (plantedMisses.length === 0) {
  fail("the planted under-refusal did not turn the matrix red")
}
console.log(
  `planted: the under-refusal turned it red (${plantedMisses.length} case(s), first: ${plantedMisses[0]})`,
)
console.log("matrix: done")
