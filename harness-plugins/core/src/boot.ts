/**
 * The agent's own load command, recognised from the command text.
 *
 * This is the one thing the adapter reads: the command the agent issued, never
 * the text a ctx command printed. The boot replay that follows a load is built
 * by the tasks after this one; nothing here receives ctx's output.
 */

export interface LoadCommand {
  unit: string
  page: number | null
}

const UNIT = /^[A-Za-z0-9][A-Za-z0-9._-]*$/
const WRAPPERS = new Set(["env", "command", "time", "nohup", "sudo"])

/**
 * The unit a load command names, or null when the command is anything else.
 *
 * The command is split at the shell separators and each segment is read from its
 * command position after environment assignments and wrapper commands are
 * stripped, so a mention inside echo or grep is not a load. Both `ctx unit load`
 * and `ctx run ctx unit load` are accepted, and one optional page number.
 */
export function parseLoadCommand(command: string): LoadCommand | null {
  for (const segment of splitSegments(command)) {
    const tokens = stripSegment(segment.split("\n").flatMap(tokenize))
    if (tokens.length === 0) continue
    const head = tokens[0].split("/").pop()
    if (head !== "ctx" || tokens[1] !== "unit" || tokens[2] !== "load") continue
    const unit = tokens[3]
    if (!unit || unit.startsWith("-") || unit === "help") continue
    if (!UNIT.test(unit)) continue
    const page = tokens[4] && /^\d+$/.test(tokens[4]) ? Number(tokens[4]) : null
    return { unit, page }
  }
  return null
}

function splitSegments(command: string): string[] {
  const segments: string[] = []
  let current = ""
  let quote: string | null = null
  for (let at = 0; at < command.length; at++) {
    const char = command[at]
    if (quote) {
      current += char
      if (char === quote && command[at - 1] !== "\\") quote = null
      continue
    }
    if (char === "'" || char === '"') {
      quote = char
      current += char
      continue
    }
    if (char === "\n" || char === ";" || char === "|") {
      segments.push(current)
      current = ""
      continue
    }
    if (char === "&" && command[at + 1] === "&") {
      segments.push(current)
      current = ""
      at += 1
      continue
    }
    current += char
  }
  segments.push(current)
  return segments.filter((segment) => segment.trim() !== "")
}

function tokenize(segment: string): string[] {
  const tokens: string[] = []
  let current = ""
  let quote: string | null = null
  for (let at = 0; at < segment.length; at++) {
    const char = segment[at]
    if (quote) {
      if (char === quote) quote = null
      else if (char === "\\" && quote === '"' && at + 1 < segment.length) {
        current += segment[at + 1]
        at += 1
      } else current += char
      continue
    }
    if (char === "'" || char === '"') {
      quote = char
      continue
    }
    if (char === "\\" && at + 1 < segment.length) {
      current += segment[at + 1]
      at += 1
      continue
    }
    if (/\s/.test(char)) {
      if (current !== "") tokens.push(current)
      current = ""
      continue
    }
    current += char
  }
  if (current !== "") tokens.push(current)
  return tokens
}

function stripSegment(input: string[]): string[] {
  let tokens = [...input]
  for (let depth = 0; depth < 6; depth++) {
    while (tokens.length > 0 && /^[A-Za-z_][A-Za-z0-9_]*=/.test(tokens[0])) tokens = tokens.slice(1)
    if (tokens.length === 0) return tokens
    const head = tokens[0].split("/").pop()
    if (head === "ctx" && tokens[1] === "run") {
      tokens = tokens.slice(2)
      if (tokens[0] === "--") tokens = tokens.slice(1)
      if (tokens.length === 1 && tokens[0].includes(" ")) {
        tokens = tokenize(tokens[0])
        continue
      }
      continue
    }
    if (head !== undefined && WRAPPERS.has(head)) {
      const options = tokens[1]?.startsWith("-") ? 1 : 0
      if (head === "command" && (tokens[1] === "-v" || tokens[1] === "-V")) return []
      tokens = tokens.slice(1 + options)
      continue
    }
    return tokens
  }
  return tokens
}
