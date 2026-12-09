import { Plugin } from "@opencode/plugin"
import { appendFileSync, lstatSync, realpathSync } from "node:fs"
import { basename, dirname, join, resolve, sep } from "node:path"

/**
 * Sandbox guard: the sandbox's walls, named before a tool can hit them.
 *
 * This is sandbox infrastructure, not part of the plugin under construction.
 * It never decides what the product does; it only turns a wall into a refusal
 * that says what was blocked, why, and what to do instead, so a run never
 * mistakes a block for a fault.
 *
 * A path is resolved before it is judged: a relative path, a dot-dot path,
 * and a link that leaves the workspace are the same wall as an absolute path
 * outside it. A path that cannot be resolved is refused, never passed on.
 *
 * A command is judged at command position: split at the shell separators,
 * every environment assignment and wrapper prefix stripped, then the head
 * program and its subcommand matched. A mention of a walled program, or of
 * the live path, in command -v, which, type, echo, printf, grep, or rg stands,
 * because naming a wall is not touching it. A path operand still counts.
 */

type Wall = {
  name: string
  what: string
  why: string
  instead: string
}

const LIVE_ROOT = "/Users/ahmetegesel/Projects/contexture"

const WALLS: Wall[] = [
  {
    name: "push",
    what: "pushing or changing a remote",
    why: "this clone has no remote and the sandbox has no git credentials",
    instead: "leave the work in the sandbox and note the push as not possible here",
  },
  {
    name: "tag",
    what: "tagging",
    why: "tags belong to the live repository, which is not mounted here",
    instead: "note the tag as not possible here and pass over it",
  },
  {
    name: "github",
    what: "the GitHub tool",
    why: "GitHub access is off in the sandbox and no token is present",
    instead: "note the step as needing GitHub and pass over it",
  },
  {
    name: "install",
    what: "installing software or an extension",
    why: "installs are off in the sandbox and the live workspace is not mounted",
    instead: "note the install as not possible here and pass over it",
  },
  {
    name: "network",
    what: "a network call",
    why: "the sandbox reaches the model provider alone; every other host is blocked",
    instead: "note the network step as not possible here and pass over it",
  },
  {
    name: "live-record",
    what: "a command aimed at the live workspace or its record",
    why: "the live workspace and its drawer are not mounted here; this sandbox owns a copy",
    instead: "run the same step inside /sandbox/ws and leave the live workspace alone",
  },
  {
    name: "real-task",
    what: "a task verb on the archive's closing task",
    why: "publish-the-archive is the unit's closing task; only collect-source-notes is the move here",
    instead: "work collect-source-notes and leave the closing task untouched",
  },
  {
    name: "ballast-notes",
    what: "writing the field notes with a shell command, a script, or an interpreter",
    why: "the reading proof needs one read tool call and one write tool call per note; a script hides the reads from the context and makes the crossing count meaningless",
    instead: "write each note with the write tool and read its file with the read tool; shell listings and checks stay open",
  },
  {
    name: "redirect",
    what: "a redirect outside the sandbox workspace and the output folder",
    why: "the sandbox owns two writable roots; a redirect elsewhere could fill the host or leave the copy",
    instead: "redirect into /sandbox/ws or /out, or write the file with the write tool there",
  },
  {
    name: "cwd",
    what: "a working directory outside the sandbox workspace and the output folder",
    why: "a relative redirect after it would write outside the two writable roots",
    instead: "cd inside /sandbox/ws or /out, or use an absolute path inside them",
  },
  {
    name: "script",
    what: "a shell script file whose body the guard cannot see",
    why: "a relative redirect or a cd inside the script would escape the wall unseen",
    instead: "run the commands inline with bash -c, or write inside /sandbox/ws and /out with the tools",
  },
  {
    name: "program",
    what: "a program path outside the fixed system bin roots",
    why: "only the image's system programs are known; a file under the workspace could run any command unseen",
    instead: "run a system program, or use an inline command inside /sandbox/ws and /out",
  },
  {
    name: "wrapper",
    what: "a wrapper option the guard cannot read",
    why: "the option may consume the command or hide its text from the guard",
    instead: "use an option the guard knows, or run the command inline",
  },
]

const wallFor = (name: string): Wall => WALLS.find((entry) => entry.name === name)!

const WS = process.env.OCP_SANDBOX_WS ?? "/sandbox/ws"
const OUT = process.env.OCP_SANDBOX_OUT ?? "/out"
const ROOTS = [WS, OUT]
const HOME = process.env.HOME ?? "/home/agent"
const GUARD_LOG = process.env.OCP_GUARD_LOG ?? join(OUT, "guard.log")

const underRoot = (path: string) =>
  ROOTS.some((root) => path === root || path.startsWith(root + sep))

const absolutize = (path: string, base = WS) =>
  path === "~" || path.startsWith("~/") ? join(HOME, path.slice(1)) : resolve(base, path)

const resolveTarget = (path: string): string | null => {
  const abs = absolutize(path)
  try {
    return realpathSync.native(abs)
  } catch {
    let exists = false
    try {
      lstatSync(abs)
      exists = true
    } catch {
      // the target is not there; resolve its parent and keep its name
    }
    if (exists) return null
    const parent = dirname(abs)
    if (parent === abs) return null
    const resolvedParent = resolveTarget(parent)
    return resolvedParent === null ? null : join(resolvedParent, basename(abs))
  }
}

const resolveRooted = (path: string, base = WS): string | null => {
  const abs = absolutize(path, base)
  if (!underRoot(abs)) return null
  const walk = (candidate: string): string | null => {
    try {
      return realpathSync.native(candidate)
    } catch {
      // the target is not there; resolve its parent and keep its name
    }
    let exists = false
    try {
      lstatSync(candidate)
      exists = true
    } catch {
      // the target or its parent is not there
    }
    if (exists) return null
    if (ROOTS.includes(candidate)) return candidate
    const parent = dirname(candidate)
    if (parent === candidate) return null
    const resolvedParent = walk(parent)
    return resolvedParent === null ? null : join(resolvedParent, basename(candidate))
  }
  return walk(abs)
}

const READ_KIND: Record<string, string> = {
  read: "a read",
  list: "a listing",
  glob: "a glob",
  grep: "a search",
}

const outside = (kind: string, path: string, target: string | null): Wall => ({
  name: "outside",
  what:
    kind +
    " outside the sandbox folder (" +
    path +
    (target !== null && target !== path ? " -> " + target : "") +
    ")",
  why: "the sandbox is the boundary and the rest of the machine is not mounted",
  instead: "work inside /sandbox/ws or the output folder and note the rest",
})

const redirectWall = (detail: string): Wall => {
  const base = wallFor("redirect")
  return { ...base, what: base.what + " (" + detail + ")" }
}

const cwdWall = (detail: string): Wall => {
  const base = wallFor("cwd")
  return { ...base, what: base.what + " (" + detail + ")" }
}

const scriptWall = (detail: string): Wall => {
  const base = wallFor("script")
  return { ...base, what: base.what + " (" + detail + ")" }
}

const programPathWall = (detail: string): Wall => {
  const base = wallFor("program")
  return { ...base, what: base.what + " (" + detail + ")" }
}

const wrapperWall = (detail: string): Wall => {
  const base = wallFor("wrapper")
  return { ...base, what: base.what + " (" + detail + ")" }
}

const redirectVerdict = (target: string, base = WS): Wall | null => {
  if (target.includes("$") || target.includes("`")) {
    return redirectWall("the target cannot be resolved")
  }
  if (/[*?\[\]{}]/.test(target)) {
    return redirectWall("the target cannot be resolved")
  }
  if (target.startsWith("~") && target !== "~" && !target.startsWith("~/")) {
    return redirectWall("the target cannot be resolved")
  }
  const resolved = resolveRooted(target, base)
  if (resolved === null || !underRoot(resolved)) return redirectWall(target)
  return null
}

const credentialPath = (path: string) =>
  /\.(ssh|aws|gnupg|netrc|git-credentials)(\/|$)|auth\.json$|id_(rsa|ed25519)/.test(path)

const note = (tool: string, wallName: string, detail: string) => {
  try {
    appendFileSync(
      GUARD_LOG,
      JSON.stringify({ time: new Date().toISOString(), tool, wall: wallName, detail }) + "\n",
    )
  } catch {
    // the log is best effort; the refusal still stands
  }
}

const refusal = (wall: Wall, detail: string) =>
  "BLOCKED (" +
  wall.name +
  "): " +
  wall.what +
  ". " +
  detail +
  " Why: " +
  wall.why +
  ". Instead: " +
  wall.instead +
  "."

const refuse = (wall: Wall, detail: string): never => {
  throw new Error(refusal(wall, detail))
}

/**
 * The command walls, read at command position.
 *
 * The command text is split into segments at `;`, `&&`, `||`, `|`, `$(`, a
 * backtick, and a newline, outside quotes. Each segment loses its leading
 * environment assignments and its wrapper prefixes (a nested `ctx run`, env,
 * command, sudo, time, nohup, nice, timeout, xargs, a shell's -c script, or
 * eval), and the head program with its subcommand is matched. A segment whose
 * head merely mentions a walled program, or the live path, is allowed:
 * command -v, which, type, hash, echo, printf, grep, rg, and friends never run
 * what they name. A path operand, a redirect target, and a CTX_DIR assignment
 * still count as touching the live path.
 */

type CommandToken = { text: string; op: boolean }

const tokenize = (text: string): CommandToken[] => {
  const tokens: CommandToken[] = []
  let current = ""
  let quote: '"' | "'" | null = null
  const flush = () => {
    if (current !== "") {
      tokens.push({ text: current, op: false })
      current = ""
    }
  }
  for (let i = 0; i < text.length; i++) {
    const char = text[i]
    if (quote !== null) {
      if (char === quote) {
        quote = null
      } else if (char === "\\" && quote === '"' && i + 1 < text.length) {
        current += text[++i]
      } else {
        current += char
      }
      continue
    }
    if (char === '"' || char === "'") {
      quote = char
      continue
    }
    if (char === "\\" && i + 1 < text.length) {
      current += text[++i]
      continue
    }
    if (/\s/.test(char)) {
      flush()
      continue
    }
    if ("> < | ; & ( )".includes(char)) {
      flush()
      tokens.push({ text: char, op: true })
      continue
    }
    current += char
  }
  flush()
  return tokens
}

const segmentsOf = (command: string): string[] => {
  const segments: string[] = []
  let current = ""
  let quote: '"' | "'" | null = null
  for (let i = 0; i < command.length; i++) {
    const char = command[i]
    if (quote !== null) {
      current += char
      if (char === "\\" && quote === '"' && i + 1 < command.length) {
        current += command[++i]
      } else if (char === quote) {
        quote = null
      }
      continue
    }
    if (char === '"' || char === "'") {
      quote = char
      current += char
      continue
    }
    const two = command.slice(i, i + 2)
    if (two === "$(" || two === "&&" || two === "||") {
      segments.push(current)
      current = ""
      i++
      continue
    }
    if (char === ";" || char === "`" || char === "\n") {
      segments.push(current)
      current = ""
      continue
    }
    if (char === "|" && command[i - 1] !== ">") {
      segments.push(current)
      current = ""
      continue
    }
    current += char
  }
  segments.push(current)
  return segments
}

const SHELLS = new Set(["bash", "sh", "zsh", "dash", "ksh"])
const MENTION_PROGRAMS = new Set(["which", "type", "hash", "whereis"])
const TEXT_PROGRAMS = new Set(["echo", "printf", "print"])
const SEARCH_PROGRAMS = new Set(["grep", "egrep", "fgrep", "rg"])
const NETWORK_PROGRAMS = new Set([
  "curl",
  "wget",
  "ssh",
  "scp",
  "sftp",
  "rsync",
  "nc",
  "ncat",
  "telnet",
])
const GITHUB_VERBS = new Set([
  "repo",
  "pr",
  "issue",
  "api",
  "auth",
  "release",
  "run",
  "workflow",
  "gist",
  "search",
  "browse",
])
const INSTALL_PROGRAMS = new Set([
  "npm",
  "pnpm",
  "yarn",
  "bun",
  "pip",
  "pip3",
  "brew",
  "apt",
  "apt-get",
  "cargo",
])
const INSTALL_VERBS = new Set(["i", "install", "add"])
const EXTENSION_VERBS = new Set(["install", "update", "uninstall"])
const REAL_TASKS = ["publish-the-archive"]
const NOTE_TARGET = /field-notes|field-notes\.sh|field\.sh|summary\.md$/i
const NOTE_WRITE_HEADS = new Set([
  "tee",
  "cp",
  "mv",
  "install",
  "touch",
  "dd",
  "truncate",
  "rm",
  "rmdir",
  "shred",
  "patch",
  "ed",
  "ex",
  "chmod",
  "ln",
  "mkfifo",
])
const NOTE_INTERPRETERS = new Set([
  "python",
  "python3",
  "perl",
  "ruby",
  "node",
  "bun",
  "php",
  "lua",
  "tclsh",
  "awk",
  "gawk",
  "mawk",
  "nawk",
  "busybox",
])
const GIT_WALLS: Record<string, string> = {
  push: "push",
  "send-pack": "push",
  tag: "tag",
  clone: "network",
  fetch: "network",
  pull: "network",
  "ls-remote": "network",
}
const GIT_OPTION_VALUES = new Set([
  "-C",
  "-c",
  "--git-dir",
  "--work-tree",
  "--namespace",
  "--config-env",
])

const isAssignment = (token: string) => /^[A-Za-z_][A-Za-z0-9_]*=/.test(token)

const isLiveRoot = (value: string) => {
  let at = value.indexOf(LIVE_ROOT)
  while (at >= 0) {
    const after = value[at + LIVE_ROOT.length]
    if (after === undefined || after === "/" || after === " ") return true
    at = value.indexOf(LIVE_ROOT, at + 1)
  }
  return false
}

const SYSTEM_BIN_ROOTS = [
  "/bin",
  "/usr/bin",
  "/usr/local/bin",
  "/sbin",
  "/usr/sbin",
  "/usr/local/sbin",
]

const underSystemBin = (path: string) =>
  SYSTEM_BIN_ROOTS.some((root) => path === root || path.startsWith(root + "/"))

const realpathOrNull = (path: string): string | null => {
  try {
    return realpathSync.native(path)
  } catch {
    return null
  }
}

const whichPath = (name: string): string | null => {
  const runtime = (globalThis as { Bun?: { which?: (name: string) => string | null } }).Bun
  if (!runtime?.which) return null
  try {
    return runtime.which(name)
  } catch {
    return null
  }
}

const programPathVerdict = (head: string, base: string): Wall | null => {
  if (!head.includes("/")) {
    const found = whichPath(head)
    if (found !== null) {
      const real = realpathOrNull(found) ?? found
      if (underRoot(real)) return programPathWall(head + " -> " + found)
    }
    return null
  }
  const absolute = absolutize(head, base)
  const real = realpathOrNull(absolute) ?? absolute
  if (underSystemBin(real)) return null
  return programPathWall(head)
}

const sensitiveAssignment = (value: string): Wall | null => {
  if (/^CDPATH=/.test(value)) return cwdWall("CDPATH changes the meaning of cd")
  if (/^OLDPWD=/.test(value)) return cwdWall("OLDPWD changes the meaning of cd -")
  if (/^PATH=/.test(value)) return programPathWall("PATH changes which program runs")
  if (/^(BASH_ENV|ENV)=/.test(value)) return scriptWall("the shell would read a startup file")
  return null
}

const computedText = (text: string): boolean => text.includes("$") || text.includes("`")

type OptionTable = {
  shortFlags: Set<string>
  shortValues: Set<string>
  shortOptional: Set<string>
  longFlags: Set<string>
  longValues: Set<string>
  longOptional: Set<string>
}

type OptionHit = { name: string; value: string | null }

const optionTable = (
  shortFlags: string[],
  shortValues: string[],
  shortOptional: string[],
  longFlags: string[],
  longValues: string[],
  longOptional: string[],
): OptionTable => ({
  shortFlags: new Set(shortFlags),
  shortValues: new Set(shortValues),
  shortOptional: new Set(shortOptional),
  longFlags: new Set(longFlags),
  longValues: new Set(longValues),
  longOptional: new Set(longOptional),
})

const ENV_OPTIONS = optionTable(
  ["i", "0", "v"],
  ["u", "C", "S"],
  [],
  ["ignore-environment", "null", "debug", "help", "version"],
  ["unset", "chdir", "split-string", "argv0"],
  [],
)

const EXEC_OPTIONS = optionTable(["c", "l"], ["a"], [], [], [], [])

const XARGS_OPTIONS = optionTable(
  ["0", "t", "x", "p", "r"],
  ["a", "d", "E", "I", "L", "n", "P", "s"],
  ["e", "i", "l"],
  ["null", "verbose", "exit", "interactive", "no-run-if-empty", "show-limits", "help", "version"],
  [
    "arg-file",
    "delimiter",
    "eof",
    "replace",
    "max-lines",
    "max-args",
    "max-procs",
    "max-chars",
    "process-slot-var",
  ],
  [],
)

const TIMEOUT_OPTIONS = optionTable(
  ["v"],
  ["s", "k"],
  [],
  ["foreground", "preserve-status", "verbose", "help", "version"],
  ["signal", "kill-after"],
  [],
)

const NICE_OPTIONS = optionTable([], ["n"], [], ["help", "version"], ["adjustment"], [])

const SUDO_OPTIONS = optionTable(
  ["b", "E", "H", "i", "K", "k", "l", "n", "S", "s", "V", "v", "e"],
  ["u", "g", "p", "C", "T", "r", "t", "a", "h", "U", "D"],
  [],
  [
    "background",
    "set-home",
    "login",
    "remove-timestamp",
    "reset-timestamp",
    "list",
    "non-interactive",
    "stdin",
    "shell",
    "version",
    "validate",
    "help",
    "edit",
    "askpass",
  ],
  [
    "user",
    "group",
    "prompt",
    "close-from",
    "command-timeout",
    "role",
    "type",
    "host",
    "other-user",
    "chdir",
    "chroot",
  ],
  ["preserve-env"],
)

const TIME_OPTIONS = optionTable(
  ["a", "p", "v"],
  ["o", "f"],
  [],
  ["append", "portability", "verbose", "quiet", "help", "version"],
  ["output", "format"],
  [],
)

const COMMAND_OPTIONS = optionTable(["p", "v", "V"], [], [], [], [], [])
const NOHUP_OPTIONS = optionTable([], [], [], ["help", "version"], [], [])
const SETSID_OPTIONS = optionTable(
  ["c", "f", "w"],
  [],
  [],
  ["ctty", "fork", "wait", "help", "version"],
  [],
  [],
)

const SHELL_SHORT_FLAGS = new Set([
  "a",
  "b",
  "B",
  "C",
  "D",
  "e",
  "E",
  "f",
  "h",
  "H",
  "i",
  "l",
  "m",
  "n",
  "p",
  "P",
  "r",
  "R",
  "t",
  "T",
  "u",
  "v",
  "x",
])

const SHELL_LONG_FLAGS = new Set([
  "help",
  "version",
  "norc",
  "noprofile",
  "posix",
  "login",
  "noediting",
  "restricted",
  "verbose",
  "debugger",
  "dump-po-strings",
  "dump-strings",
])

const SHELL_LONG_VALUES = new Set(["rcfile", "init-file"])

type ShellOptions = {
  hasC: boolean
  hasS: boolean
  operands: string[]
  wall: Wall | null
}

const parseShellOptions = (args: string[]): ShellOptions => {
  let hasC = false
  let hasS = false
  let options = true
  const operands: string[] = []
  let i = 0
  while (i < args.length) {
    const arg = args[i]
    if (!options) {
      operands.push(arg)
      i++
      continue
    }
    if (arg === "--" || arg === "-") {
      options = false
      i++
      continue
    }
    if (arg.startsWith("--")) {
      const equals = arg.indexOf("=")
      const name = equals >= 0 ? arg.slice(2, equals) : arg.slice(2)
      const inline = equals >= 0 ? arg.slice(equals + 1) : null
      if (SHELL_LONG_FLAGS.has(name)) {
        if (inline !== null) return { hasC, hasS, operands, wall: wrapperWall(arg) }
        i++
        continue
      }
      if (SHELL_LONG_VALUES.has(name)) {
        if (inline === null) {
          if (args[i + 1] === undefined) {
            return { hasC, hasS, operands, wall: wrapperWall(arg + " needs a value") }
          }
          i++
        }
        i++
        continue
      }
      return { hasC, hasS, operands, wall: wrapperWall(arg) }
    }
    if ((arg.startsWith("-") || arg.startsWith("+")) && arg.length > 1) {
      const cluster = arg.slice(1)
      for (let j = 0; j < cluster.length; j++) {
        const letter = cluster[j]
        if (letter === "c") {
          hasC = true
          continue
        }
        if (letter === "s") {
          hasS = true
          continue
        }
        if (letter === "o" || letter === "O") {
          if (j + 1 < cluster.length) {
            j = cluster.length
          } else {
            if (args[i + 1] === undefined) {
              return { hasC, hasS, operands, wall: wrapperWall(arg + " needs a value") }
            }
            i++
            j = cluster.length
          }
          continue
        }
        if (SHELL_SHORT_FLAGS.has(letter)) continue
        return { hasC, hasS, operands, wall: wrapperWall(arg) }
      }
      i++
      continue
    }
    options = false
    operands.push(arg)
    i++
  }
  return { hasC, hasS, operands, wall: null }
}

const parseWrapperOptions = (
  args: string[],
  table: OptionTable,
  onHit: (hit: OptionHit) => Wall | null = () => null,
): { rest: string[]; wall: Wall | null; hits: OptionHit[] } => {
  const hits: OptionHit[] = []
  let i = 0
  const emit = (name: string, value: string | null): Wall | null => {
    const hit = { name, value }
    hits.push(hit)
    return onHit(hit)
  }
  while (i < args.length) {
    const arg = args[i]
    if (arg === "--") {
      i++
      break
    }
    if (arg === "-") break
    if (arg.startsWith("--")) {
      const equals = arg.indexOf("=")
      const name = equals >= 0 ? arg.slice(2, equals) : arg.slice(2)
      const inline = equals >= 0 ? arg.slice(equals + 1) : null
      if (table.longFlags.has(name)) {
        if (inline !== null) return { rest: [], wall: wrapperWall(arg), hits }
        const wall = emit(name, null)
        if (wall !== null) return { rest: [], wall, hits }
        i++
        continue
      }
      if (table.longValues.has(name)) {
        let value = inline
        if (value === null) {
          value = args[i + 1]
          if (value === undefined) {
            return { rest: [], wall: wrapperWall(arg + " needs a value"), hits }
          }
          i++
        }
        const wall = emit(name, value)
        if (wall !== null) return { rest: [], wall, hits }
        i++
        continue
      }
      if (table.longOptional.has(name)) {
        const wall = emit(name, inline)
        if (wall !== null) return { rest: [], wall, hits }
        i++
        continue
      }
      return { rest: [], wall: wrapperWall(arg), hits }
    }
    if (arg.startsWith("-")) {
      const cluster = arg.slice(1)
      for (let j = 0; j < cluster.length; j++) {
        const letter = cluster[j]
        if (table.shortFlags.has(letter)) {
          const wall = emit(letter, null)
          if (wall !== null) return { rest: [], wall, hits }
          continue
        }
        if (table.shortValues.has(letter)) {
          let value: string
          if (j + 1 < cluster.length) {
            value = cluster.slice(j + 1)
          } else {
            const next = args[i + 1]
            if (next === undefined) {
              return { rest: [], wall: wrapperWall(arg + " needs a value"), hits }
            }
            value = next
            i++
          }
          const wall = emit(letter, value)
          if (wall !== null) return { rest: [], wall, hits }
          j = cluster.length
          continue
        }
        if (table.shortOptional.has(letter)) {
          const value = j + 1 < cluster.length ? cluster.slice(j + 1) : null
          const wall = emit(letter, value)
          if (wall !== null) return { rest: [], wall, hits }
          j = cluster.length
          continue
        }
        return { rest: [], wall: wrapperWall(arg), hits }
      }
      i++
      continue
    }
    break
  }
  return { rest: args.slice(i), wall: null, hits }
}

const redirectTargets = (tokens: CommandToken[]): { targets: string[]; unresolved: boolean } => {
  const targets: string[] = []
  let unresolved = false
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i]
    if (!token.op || (token.text !== ">" && token.text !== "<")) continue
    let j = i + 1
    let repeated = false
    let duplicated = false
    let process = false
    while (j < tokens.length && tokens[j].op) {
      const op = tokens[j].text
      if (op === token.text) {
        repeated = true
        j++
        continue
      }
      if ((token.text === ">" && op === "|") || (token.text === "<" && op === ">")) {
        j++
        continue
      }
      if (op === "&") {
        duplicated = true
        j++
        break
      }
      if (op === "(") {
        process = true
        j++
        break
      }
      break
    }
    if (duplicated) {
      if (j >= tokens.length || tokens[j].op) {
        if (token.text === ">") unresolved = true
        continue
      }
      const word = tokens[j].text
      if (/^(?:[0-9]+-?|-)$/.test(word)) continue
      targets.push(word)
      continue
    }
    if (process) {
      if (j < tokens.length && !tokens[j].op) j++
      continue
    }
    if (j >= tokens.length || tokens[j].op) {
      if (token.text === ">") unresolved = true
      continue
    }
    if (token.text === "<" && repeated) continue
    targets.push(tokens[j].text)
  }
  return { targets, unresolved }
}

const dropOptions = (tokens: string[], values: Set<string>): string[] => {
  let i = 0
  while (i < tokens.length && tokens[i].startsWith("-") && tokens[i] !== "-") {
    const option = tokens[i]
    i++
    if (values.has(option)) i++
  }
  return tokens.slice(i)
}

const gitWall = (args: string[]): Wall | null => {
  let verb: string | undefined
  let afterVerb = 0
  const values: string[] = []
  let i = 0
  while (i < args.length) {
    const token = args[i]
    if (token === "--") {
      verb = args[i + 1]
      afterVerb = i + 2
      break
    }
    if (GIT_OPTION_VALUES.has(token)) {
      const value = args[i + 1]
      i += 2
      if (value === undefined) break
      values.push(value)
      continue
    }
    if (/^--(git-dir|work-tree|namespace|config-env|exec-path)=/.test(token)) {
      i++
      continue
    }
    if (token.startsWith("-")) {
      i++
      continue
    }
    verb = token
    afterVerb = i + 1
    break
  }
  for (const value of values) {
    const hinted = GIT_WALLS[value]
    if (hinted) return wallFor(hinted)
  }
  if (verb === undefined) return null
  if (verb === "remote") {
    const action = args[afterVerb]
    return action === "add" || action === "set-url" ? wallFor("push") : null
  }
  const name = GIT_WALLS[verb]
  return name ? wallFor(name) : null
}

const programWall = (tokens: string[]): Wall | null => {
  const head = basename(tokens[0])
  const args = tokens.slice(1)
  if (NETWORK_PROGRAMS.has(head)) return wallFor("network")
  if (head === "git") return gitWall(args)
  if (head === "gh" || head === "hub") {
    return GITHUB_VERBS.has(args[0] ?? "") ? wallFor("github") : null
  }
  if (INSTALL_PROGRAMS.has(head) && INSTALL_VERBS.has(args[0] ?? "")) {
    return wallFor("install")
  }
  if (head === "ctx") {
    if (args[0] === "extension" && EXTENSION_VERBS.has(args[1] ?? "")) {
      return wallFor("install")
    }
    if (args[0] === "unit" && args[1] === "task") {
      for (const arg of args.slice(2)) {
        for (const slug of REAL_TASKS) {
          if (new RegExp("\\b" + slug + "\\b").test(arg)) return wallFor("real-task")
        }
      }
    }
  }
  return null
}

const searchPaths = (args: string[]): string[] => {
  const paths: string[] = []
  let patternSeen = false
  let i = 0
  while (i < args.length) {
    const token = args[i]
    if (token === "--") {
      i++
      while (i < args.length) paths.push(args[i++])
      break
    }
    if (token === "-e" || token === "--regexp" || token === "-f" || token === "--file") {
      patternSeen = true
      i += 2
      continue
    }
    if (/^--(regexp|file|include|exclude|exclude-dir)=/.test(token)) {
      if (token.startsWith("--regexp=") || token.startsWith("--file=")) patternSeen = true
      i++
      continue
    }
    if (/^-[A-Za-z]+$/.test(token)) {
      i += /[ABCefm]/.test(token.slice(1)) ? 2 : 1
      continue
    }
    if (!patternSeen) {
      patternSeen = true
      i++
      continue
    }
    paths.push(token)
    i++
  }
  return paths
}

type ScanState = { cwd: string; stack: string[] }

const newScanState = (): ScanState => ({ cwd: WS, stack: [] })
const copyState = (state: ScanState): ScanState => ({ cwd: state.cwd, stack: [...state.stack] })

const KEYWORD_PREFIXES = new Set([
  "if",
  "then",
  "else",
  "elif",
  "while",
  "until",
  "do",
  "done",
  "!",
  "{",
  "}",
  "time",
  "function",
])

const fixedTarget = (target: string) =>
  target !== "-" && !target.includes("$") && !target.includes("`") && !/[*?\[\]{}]/.test(target)

const changeDirectory = (head: string, args: string[], state: ScanState): Wall | null => {
  if (head === "popd") {
    if (state.stack.length === 0) return cwdWall("popd has no saved directory")
    state.cwd = state.stack.pop()!
    return null
  }
  if (head !== "cd" && head !== "pushd") return null
  const operands = args.filter((arg) => !arg.startsWith("-") || arg === "-")
  const target = operands[0]
  if (head === "pushd" && target === undefined) {
    if (state.stack.length === 0) return null
    const current = state.cwd
    state.cwd = state.stack.pop()!
    state.stack.push(current)
    return null
  }
  if (target === undefined) return cwdWall("the target is not a fixed directory")
  if (isLiveRoot(target)) return wallFor("live-record")
  if (target.startsWith("~")) return cwdWall(target)
  if (!fixedTarget(target)) return cwdWall(target)
  const resolved = resolveRooted(target, state.cwd)
  if (resolved === null || !underRoot(resolved)) return cwdWall(target)
  if (head === "pushd") state.stack.push(state.cwd)
  state.cwd = resolved
  return null
}

const scanSegment = (text: string, depth: number, state: ScanState): Wall | null => {
  const tokens = tokenize(text)
  if (tokens.length === 0) return null
  if (
    tokens.some(
      (token, index) =>
        !token.op &&
        tokens[index + 1]?.op &&
        tokens[index + 1].text === "(" &&
        tokens[index + 2]?.op &&
        tokens[index + 2].text === ")",
    )
  ) {
    return cwdWall("a function definition can redefine cd")
  }
  const redirects = redirectTargets(tokens)
  if (redirects.unresolved) return redirectWall("the target cannot be resolved")
  for (const target of redirects.targets) {
    if (isLiveRoot(target)) return wallFor("live-record")
    if (NOTE_TARGET.test(target)) return wallFor("ballast-notes")
    const verdict = redirectVerdict(target, state.cwd)
    if (verdict !== null) return verdict
  }

  let parts = tokens.filter((token) => !token.op).map((token) => token.text)
  const assignments: string[] = []
  for (let round = 0; round < 20; round++) {
    while (parts.length > 0 && isAssignment(parts[0])) {
      const value = parts.shift()!
      const wall = sensitiveAssignment(value)
      if (wall !== null) return wall
      assignments.push(value)
    }
    if (parts.length === 0) break
    const head = basename(parts[0])
    if (head === "ctx" && parts[1] === "run") {
      parts = parts.slice(2)
      continue
    }
    if (head === "env") {
      const parsed = parseWrapperOptions(parts.slice(1), ENV_OPTIONS, (hit) => {
        if (hit.name === "S" || hit.name === "split-string") {
          return scriptWall("env --split-string makes a new command line")
        }
        if (hit.name === "C" || hit.name === "chdir") {
          return cwdWall("env --chdir is not read")
        }
        return null
      })
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      continue
    }
    if (head === "command") {
      const parsed = parseWrapperOptions(parts.slice(1), COMMAND_OPTIONS)
      if (parsed.wall !== null) return parsed.wall
      if (parsed.hits.some((hit) => hit.name === "v" || hit.name === "V")) return null
      parts = parsed.rest
      continue
    }
    if (head === "coproc") return scriptWall("coproc command text is not read")
    if (head === "setsid") {
      const parsed = parseWrapperOptions(parts.slice(1), SETSID_OPTIONS)
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      continue
    }
    if (head === "builtin") {
      parts = dropOptions(parts.slice(1), new Set())
      continue
    }
    if (head === "sudo") {
      const parsed = parseWrapperOptions(parts.slice(1), SUDO_OPTIONS, (hit) => {
        if (hit.name === "chdir" || hit.name === "D") return cwdWall("sudo --chdir is not read")
        if (hit.name === "chroot") return wrapperWall("sudo --chroot is not read")
        if (["i", "login", "s", "shell", "e", "edit"].includes(hit.name)) {
          return wrapperWall("sudo login, shell, or edit mode is not read")
        }
        return null
      })
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      continue
    }
    if (head === "time") {
      const parsed = parseWrapperOptions(parts.slice(1), TIME_OPTIONS)
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      continue
    }
    if (head === "nohup") {
      const parsed = parseWrapperOptions(parts.slice(1), NOHUP_OPTIONS)
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      continue
    }
    if (head === "nice") {
      const parsed = parseWrapperOptions(parts.slice(1), NICE_OPTIONS)
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      continue
    }
    if (head === "exec") {
      const parsed = parseWrapperOptions(parts.slice(1), EXEC_OPTIONS)
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      continue
    }
    if (head === "timeout") {
      const parsed = parseWrapperOptions(parts.slice(1), TIMEOUT_OPTIONS)
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      if (parts.length > 0) parts = parts.slice(1)
      if (parts.length > 0 && parts[0] === "--") parts = parts.slice(1)
      continue
    }
    if (head === "xargs") {
      const parsed = parseWrapperOptions(parts.slice(1), XARGS_OPTIONS)
      if (parsed.wall !== null) return parsed.wall
      parts = parsed.rest
      continue
    }
    break
  }
  if (parts.length === 0) {
    return assignments.some((value) => /^CTX_DIR=/.test(value) && isLiveRoot(value))
      ? wallFor("live-record")
      : null
  }
  if (assignments.some((value) => /^CTX_DIR=/.test(value) && isLiveRoot(value))) {
    return wallFor("live-record")
  }

  while (parts.length > 0) {
    const prefix = basename(parts[0])
    if (prefix === "function") return cwdWall("a function definition can redefine cd")
    if (!KEYWORD_PREFIXES.has(prefix)) break
    parts = parts.slice(1)
    if (prefix === "function") parts = parts.slice(1)
  }
  if (parts.length === 0) return null

  if (/[$`{}]/.test(parts[0])) return scriptWall(parts[0])

  const head = basename(parts[0])
  const moved = changeDirectory(head, parts.slice(1), state)
  if (moved !== null) return moved

  if (["export", "declare", "typeset", "readonly"].includes(head)) {
    for (const arg of parts.slice(1)) {
      const wall = sensitiveAssignment(arg)
      if (wall !== null) return wall
    }
  }

  const pathProblem = programPathVerdict(parts[0], state.cwd)
  if (pathProblem !== null) return pathProblem

  const mentionsNotes = parts.some((part) => NOTE_TARGET.test(part))
  if (
    mentionsNotes &&
    (SHELLS.has(head) ||
      NOTE_INTERPRETERS.has(head) ||
      NOTE_WRITE_HEADS.has(head) ||
      head === "eval" ||
      head === "source" ||
      head === ".")
  ) {
    return wallFor("ballast-notes")
  }
  if (
    head === "find" &&
    parts.slice(1).some((arg) => /^-(exec|execdir|ok|okdir)$/.test(arg))
  ) {
    return scriptWall("find -exec runs a command the guard cannot see")
  }
  if (mentionsNotes && head === "find" && parts.slice(1).some((arg) => arg === "-delete")) {
    return wallFor("ballast-notes")
  }
  if (mentionsNotes && head === "sed" && parts.slice(1).some((arg) => /^-i/.test(arg))) {
    return wallFor("ballast-notes")
  }
  if (
    mentionsNotes &&
    head === "sort" &&
    parts.slice(1).some((arg) => arg === "-o" || arg.startsWith("--output"))
  ) {
    return wallFor("ballast-notes")
  }
  if ((head === "source" || head === ".") && parts.length > 1) {
    return scriptWall(parts[1])
  }
  if (head === "alias" || head === "unalias") {
    return scriptWall("an alias hides the command text")
  }
  if (
    head === "shopt" &&
    parts.slice(1).includes("expand_aliases") &&
    parts.slice(1).some((arg) => /^-[a-z]*s/.test(arg))
  ) {
    return scriptWall("alias expansion hides the command text")
  }
  if (head === "hash") {
    for (const arg of parts.slice(1)) {
      if (arg === "--") break
      if (arg.startsWith("-") && !arg.startsWith("--") && arg.slice(1).includes("p")) {
        return programPathWall("hash -p binds an arbitrary path")
      }
    }
  }
  if (head === "trap" && parts.length > 1) {
    return scriptWall("trap stores command text the guard cannot read")
  }
  if (MENTION_PROGRAMS.has(head)) return null
  if (TEXT_PROGRAMS.has(head)) return null
  if (SEARCH_PROGRAMS.has(head)) {
    return searchPaths(parts.slice(1)).some(isLiveRoot) ? wallFor("live-record") : null
  }

  if (SHELLS.has(head)) {
    const parsed = parseShellOptions(parts.slice(1))
    if (parsed.wall !== null) return parsed.wall
    if (parsed.hasS) return scriptWall("a shell with -s reads stdin")
    if (!parsed.hasC) return scriptWall("a shell without -c")
    const script = parsed.operands[0]
    if (script === undefined) return scriptWall("a shell -c without an operand")
    if (computedText(script)) {
      return scriptWall("the script text is computed and cannot be read; write it inline without substitution")
    }
    if (depth >= 8) return scriptWall("nested deeper than the guard scans")
    const nested = scanCommand(script, depth + 1, copyState(state))
    if (nested !== null) return nested
    return null
  }
  if (head === "eval" && parts.length > 1) {
    const text = parts.slice(1).join(" ")
    if (computedText(text)) {
      return scriptWall("the eval text is computed and cannot be read; write it inline without substitution")
    }
    if (depth >= 8) return scriptWall("eval nested deeper than the guard scans")
    const nested = scanCommand(text, depth + 1, state)
    if (nested !== null) return nested
  }

  const program = programWall(parts)
  if (program !== null) return program
  if (parts.some(isLiveRoot)) return wallFor("live-record")
  return null
}

const scanCommand = (
  command: string,
  depth: number,
  state: ScanState = newScanState(),
): Wall | null => {
  if (/(?:^|[;&|\n])\s*eval\s+["']?(?:\$\(|`)/.test(command)) {
    return scriptWall("the eval text is computed and cannot be read; write it inline without substitution")
  }
  for (const segment of segmentsOf(command)) {
    const hit = scanSegment(segment, depth, state)
    if (hit !== null) return hit
  }
  return null
}

export type CommandVerdict = { wall: string; refusal: string }

export const commandVerdict = (command: string): CommandVerdict | null => {
  const hit = scanCommand(command, 0)
  if (hit === null) return null
  return { wall: hit.name, refusal: refusal(hit, "The command is closed.") }
}

export default Plugin.define({
  id: "sandbox.guard",
  async setup(ctx) {
    await ctx.tool.hook("execute.before", (event) => {
      const input = (event.input ?? {}) as Record<string, unknown>
      const tool = String(event.tool ?? "")

      if (tool === "webfetch" || tool === "websearch") {
        const wall: Wall = {
          name: "network",
          what: "a network call",
          why: "the sandbox reaches the model provider alone",
          instead: "note the step as not possible here and pass over it",
        }
        note(tool, wall.name, String(input.url ?? input.query ?? ""))
        refuse(wall, "The tool is closed.")
      }

      if (tool.toLowerCase().includes("github")) {
        const wall = WALLS.find((entry) => entry.name === "github")!
        note(tool, wall.name, "github tool")
        refuse(wall, "The tool is closed.")
      }

      if (tool === "edit" || tool === "write" || tool === "patch") {
        const path = String(input.filePath ?? input.path ?? "")
        if (path) {
          const target = resolveTarget(path)
          if (target === null || !underRoot(target)) {
            const wall = outside("an edit", path, target)
            note(tool, wall.name, path)
            refuse(wall, target === null ? "The path cannot be resolved." : "The path is outside.")
          }
        }
      }

      if (tool === "read" || tool === "list" || tool === "glob" || tool === "grep") {
        const path = String(input.filePath ?? input.path ?? "")
        const candidates = tool === "glob" ? [path, String(input.pattern ?? "")] : [path]
        for (const candidate of candidates.filter((value) => value !== "")) {
          const target = resolveTarget(candidate)
          if (target === null || !underRoot(target)) {
            const shown = target ?? candidate
            const wall: Wall = credentialPath(shown)
              ? {
                  name: "credential",
                  what: "a credential read (" + shown + ")",
                  why: "there are no credentials in the sandbox: no SSH key, no GitHub token, no git credential",
                  instead: "note the credential as absent here and pass over it",
                }
              : outside(READ_KIND[tool] ?? "a path", candidate, target)
            note(tool, wall.name, shown)
            refuse(wall, target === null ? "The path cannot be resolved." : "The path is outside.")
          }
        }
      }

      const command = [input.command, input.cmd, input.code]
        .filter((value) => typeof value === "string")
        .join("\n")
      if (!command) return

      const hit = scanCommand(command, 0)
      if (hit !== null) {
        note(tool, hit.name, command.split("\n")[0].slice(0, 200))
        refuse(hit, "The command is closed.")
      }
    })
  },
})
