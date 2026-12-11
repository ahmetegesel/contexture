import { describe, expect, test } from "bun:test"
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"

/**
 * The no-parse rule over the adapter's and the core's source.
 *
 * A ctx command's output is the record's presentation: the adapter may receive
 * it whole, place it as given, hash it, or measure its bytes, and may read the
 * exit code. It reads into ctx's output in two ways only: by comparing a text
 * with the copy it holds, the three plain files under `hold/`, and acting only
 * on an identical match; and by taking a whole section of the composed law
 * layer or a whole block of an overlay by its heading, the one read kept in
 * `core/src/sections.ts`. The held comparison is a literal replace whose search
 * is the held copy, so a text that lacks the held bytes comes back unchanged and
 * the session is held. The heading read is a line at the first column starting
 * with the at sign, up to the next such line; nothing inside a section or block
 * is read. Nothing else of ctx's output is read into: no regex, split, search,
 * slice, trim, count, or iteration. This test reads every source file, strips
 * comments and quoted strings, follows the output through local variables,
 * function parameters, and returns, and reports every parse of a value received
 * from `.stdout` or a tool result. The literal replace with a held copy is
 * masked, and the heading read's one file is excluded and held to its own
 * shape; everything else is a finding.
 *
 * stdout is the output channel. stderr is ctx's diagnostic channel: the retry
 * ladder classifies storage exits from it and the log keeps it whole; it is
 * never placed as record text and this rule does not cover it.
 */

type Finding = {
  file: string
  line: number
  name: string
  operation: string
  text: string
}

type Source = { path: string; code: string }

const PARSING = [
  "split",
  "match",
  "matchAll",
  "exec",
  "test",
  "replace",
  "replaceAll",
  "search",
  "indexOf",
  "lastIndexOf",
  "includes",
  "startsWith",
  "endsWith",
  "slice",
  "substring",
  "substr",
  "trim",
  "trimStart",
  "trimEnd",
  "charAt",
  "charCodeAt",
  "codePointAt",
  "padStart",
  "padEnd",
  "repeat",
  "localeCompare",
  "at",
]

const EXTRACTING = ["JSON.parse", "parseInt", "parseFloat", "Number", "BigInt"]

const escape = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

/** Blank comments and quoted strings, keeping every newline and the code inside template expressions. */
function normalize(input: string): string {
  let out = ""
  let at = 0
  let quote: "'" | '"' | "`" | null = null
  while (at < input.length) {
    const char = input[at]
    const next = input[at + 1]
    if (quote === "'" || quote === '"') {
      if (char === "\\") {
        out += "  "
        at += 2
        continue
      }
      if (char === quote) {
        quote = null
        out += " "
        at += 1
        continue
      }
      out += char === "\n" ? "\n" : " "
      at += 1
      continue
    }
    if (quote === "`") {
      if (char === "\\") {
        out += "  "
        at += 2
        continue
      }
      if (char === "`") {
        quote = null
        out += " "
        at += 1
        continue
      }
      out += char === "\n" ? "\n" : char
      at += 1
      continue
    }
    if (char === "/" && next === "/") {
      while (at < input.length && input[at] !== "\n") {
        out += " "
        at += 1
      }
      continue
    }
    if (char === "/" && next === "*") {
      out += "  "
      at += 2
      while (at < input.length && !(input[at] === "*" && input[at + 1] === "/")) {
        out += input[at] === "\n" ? "\n" : " "
        at += 1
      }
      out += "  "
      at += 2
      continue
    }
    if (char === "'" || char === '"' || char === "`") {
      quote = char
      out += " "
      at += 1
      continue
    }
    out += char
    at += 1
  }
  return out
}

const lineAt = (code: string, index: number) => code.slice(0, index).split("\n").length

/**
 * The one allowed read into a text: a literal replace whose search is a held
 * copy. Its letters are masked in place, so the scanner sees no other method
 * name and every line number stays true; any other replace, and any other
 * operation, still reads as a parse.
 */
const HELD_COPIES = ["HELD_LOADER", "HELD_BOOT_SETUP", "HELD_BOOT_LOAD", "HELD_BOOT_STAMP", "HELD_HANDOFF", "held"]

function maskHeldReplace(code: string): string {
  const pattern = new RegExp("\\.\\s*replace\\s*\\(\\s*(?:" + HELD_COPIES.join("|") + ")\\s*\\.\\s*text\\s*,", "g")
  return code.replace(pattern, (found) => found.replace(/[A-Za-z]/g, "_"))
}

/** Split an argument list at top-level commas. */
function argsOf(code: string, open: number): string[] {
  const args: string[] = []
  let depth = 0
  let start = open + 1
  for (let at = open + 1; at < code.length; at++) {
    const char = code[at]
    if (char === "(" || char === "[" || char === "{") depth += 1
    else if (char === ")" || char === "]" || char === "}") {
      if (depth === 0) {
        const last = code.slice(start, at).trim()
        if (last !== "") args.push(last)
        return args
      }
      depth -= 1
    } else if (char === "," && depth === 0) {
      args.push(code.slice(start, at).trim())
      start = at + 1
    }
  }
  return args
}

function matchingBrace(code: string, open: number): number {
  let depth = 0
  for (let at = open; at < code.length; at++) {
    if (code[at] === "{") depth += 1
    else if (code[at] === "}") {
      depth -= 1
      if (depth === 0) return at
    }
  }
  return code.length
}

interface Function {
  key: string
  name: string
  params: string[]
  body: string
  bodyStart: number
}

function paramsOf(raw: string): string[] {
  if (raw.trim() === "") return []
  return raw.split(",").map((part) => {
    const name = part.trim().replace(/^[.[{]+/, "").split(/[:=\s]/)[0]
    return name.replace(/[^\w$].*$/, "")
  })
}

function functionsOf(file: string, code: string): Function[] {
  const found: Function[] = []
  const add = (name: string, raw: string, bodyStart: number) => {
    found.push({ key: file + "::" + name, name, params: paramsOf(raw), body: "", bodyStart })
  }
  for (const pattern of [
    /(?:export\s+)?(?:async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\(([^)]*)\)\s*\{/g,
    /(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?\(([^)]*)\)\s*(?::[^=]+?)?=>\s*\{/g,
    /(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?([A-Za-z_$][\w$]*)\s*=>\s*\{/g,
  ]) {
    for (const match of code.matchAll(pattern)) {
      if (match.index === undefined) continue
      const brace = code.indexOf("{", match.index + match[0].length - 1)
      add(match[1], match[2] ?? "", brace)
    }
  }
  for (const pattern of [
    /(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?\(([^)]*)\)\s*(?::[^=]+?)?=>/g,
    /(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?([A-Za-z_$][\w$]*)\s*=>/g,
  ]) {
    for (const match of code.matchAll(pattern)) {
      if (match.index === undefined) continue
      const arrow = code.indexOf("=>", match.index)
      if (arrow < 0) continue
      const after = arrow + 2
      if (code.slice(after).trimStart().startsWith("{")) continue
      const end = code.indexOf("\n", after)
      const body = code.slice(after, end < 0 ? code.length : end)
      const entry = { key: file + "::" + match[1], name: match[1], params: paramsOf(match[2] ?? ""), body, bodyStart: after }
      found.push(entry)
    }
  }
  const keyword = new Set(["if", "for", "while", "switch", "catch", "function", "with"])
  for (const match of code.matchAll(
    /(?:^|[\n,{])\s*(?:export\s+)?(?:async\s+)?(?:public\s+|private\s+|protected\s+)?([A-Za-z_$][\w$]*)\s*\(([^)]*)\)\s*\{/g,
  )) {
    if (match.index === undefined || keyword.has(match[1])) continue
    const brace = code.indexOf("{", match.index + match[0].length - 1)
    add(match[1], match[2] ?? "", brace)
  }
  for (const pattern of [
    /(?:^|[\n,{])\s*([A-Za-z_$][\w$]*)\s*:\s*(?:async\s*)?\(([^)]*)\)\s*(?::[^=\n]+?)?=>/g,
    /(?:^|[\n,{])\s*([A-Za-z_$][\w$]*)\s*:\s*(?:async\s*)?([A-Za-z_$][\w$]*)\s*=>/g,
  ]) {
    for (const match of code.matchAll(pattern)) {
      if (match.index === undefined) continue
      const arrow = code.indexOf("=>", match.index)
      if (arrow < 0) continue
      const after = arrow + 2
      if (code.slice(after).trimStart().startsWith("{")) {
        const brace = code.indexOf("{", after)
        add(match[1], match[2] ?? "", brace)
        continue
      }
      const end = code.indexOf("\n", after)
      found.push({
        key: file + "::" + match[1],
        name: match[1],
        params: paramsOf(match[2] ?? ""),
        body: code.slice(after, end < 0 ? code.length : end),
        bodyStart: after,
      })
    }
  }
  for (const match of code.matchAll(
    /(?:^|[\n,{])\s*([A-Za-z_$][\w$]*)\s*:\s*(?:async\s+)?function\s*\(([^)]*)\)\s*\{/g,
  )) {
    if (match.index === undefined) continue
    const brace = code.indexOf("{", match.index + match[0].length - 1)
    add(match[1], match[2] ?? "", brace)
  }
  return found
}

const hasWord = (text: string, name: string) => new RegExp("\\b" + escape(name) + "\\b").test(text)
const hasSource = (text: string) => /\??\.\s*stdout\b/.test(text)
const hasResultSource = (text: string) =>
  /\b(?:textOf|textOfContent)\s*\(\s*(?:event\.result|rawResult|toolResult)\b/.test(text) ||
  /\b(?:event\.result|rawResult|toolResult)\s*\??\.\s*(?:content|output)\b/.test(text)
const sourceTaint = (text: string) => hasSource(text) || hasResultSource(text)
const parsingTail = "\\s*\\.\\s*(" + PARSING.join("|") + ")\\b"

function scan(sources: Source[]): Finding[] {
  const files = sources.map((source) => ({ ...source, code: maskHeldReplace(normalize(source.code)) }))
  const functions = files.flatMap((file) => functionsOf(file.path, file.code))
  const byName = new Map<string, Function[]>()
  for (const fn of functions) {
    const list = byName.get(fn.name) ?? []
    list.push(fn)
    byName.set(fn.name, list)
  }
  const local = new Map<string, Set<string>>()
  for (const file of files) local.set(file.path, new Set())
  const paramTaint = new Map<string, Set<number>>()
  const returnsTaint = new Set<string>()

  const localsOf = (path: string) => local.get(path) ?? new Set<string>()
  const exprTainted = (path: string, text: string): boolean => {
    if (sourceTaint(text)) return true
    for (const name of localsOf(path)) if (hasWord(text, name)) return true
    for (const fn of functions) if (returnsTaint.has(fn.key) && new RegExp("\\b" + escape(fn.name) + "\\s*\\(").test(text)) return true
    return false
  }

  // Fill the function bodies now that the table is known.
  for (const fn of functions) {
    if (fn.body !== "") continue
    const file = files.find((entry) => fn.key.startsWith(entry.path + "::"))
    if (!file) continue
    const end = matchingBrace(file.code, fn.bodyStart)
    fn.body = file.code.slice(fn.bodyStart, end + 1)
  }

  let changed = true
  while (changed) {
    changed = false
    for (const file of files) {
      const scope = localsOf(file.path)
      for (const match of file.code.matchAll(/(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*(?::[^=\n]+)?=\s*([^\n;]+)/g)) {
        const expr = match[2] ?? ""
        if (!exprTainted(file.path, expr)) continue
        if (!scope.has(match[1])) {
          scope.add(match[1])
          changed = true
        }
      }
      for (const match of file.code.matchAll(/(?:const|let|var)\s*\{\s*([^}]+)\}\s*=\s*([^\n;]+)/g)) {
        if (!exprTainted(file.path, match[2] ?? "")) continue
        for (const raw of match[1].split(",")) {
          const name = raw.trim().split(/[:=]/)[0].trim()
          if (/^[A-Za-z_$][\w$]*$/.test(name) && !scope.has(name)) {
            scope.add(name)
            changed = true
          }
        }
      }
      for (const match of file.code.matchAll(/(?:const|let|var)\s*\[\s*([^\]]+)\]\s*=\s*([^\n;]+)/g)) {
        if (!exprTainted(file.path, match[2] ?? "")) continue
        for (const raw of match[1].split(",")) {
          const name = raw.trim().replace(/^[.[{]+/, "").split(/[:=]/)[0].trim()
          if (/^[A-Za-z_$][\w$]*$/.test(name) && !scope.has(name)) {
            scope.add(name)
            changed = true
          }
        }
      }
    }

    for (const fn of functions) {
      const file = files.find((entry) => fn.key.startsWith(entry.path + "::"))
      for (const match of codeCalls(file?.code ?? "", fn.name)) {
        const args = argsOf(file?.code ?? "", match.open)
        args.forEach((arg, index) => {
          if (!exprTainted(file?.path ?? "", arg)) return
          const set = paramTaint.get(fn.key) ?? new Set<number>()
          paramTaint.set(fn.key, set)
          if (fn.params[index]) localsOf(fn.key.slice(0, fn.key.indexOf("::"))).add(fn.params[index])
          if (!set.has(index)) {
            set.add(index)
            changed = true
          }
        })
      }
    }

    for (const file of files) {
      for (const match of file.code.matchAll(/\b([A-Za-z_$][\w$]*)\s*\(/g)) {
        if (match.index === undefined) continue
        const open = file.code.indexOf("(", match.index)
        const args = argsOf(file.code, open)
        const method = match.index > 0 && file.code[match.index - 1] === "."
        const lineStart = file.code.lastIndexOf("\n", match.index) + 1
        const receiver = method ? file.code.slice(lineStart, match.index).replace(/\.\s*$/, "") : ""
        const tainted = args.some((arg) => exprTainted(file.path, arg)) || (method && exprTainted(file.path, receiver))
        if (!tainted) continue
        for (const arg of args) {
          const bare = arg.trim()
          if (!/^[A-Za-z_$][\w$]*$/.test(bare)) continue
          for (const fn of byName.get(bare) ?? []) {
            if (!fn.params[0]) continue
            const scope = localsOf(fn.key.slice(0, fn.key.indexOf("::")))
            if (!scope.has(fn.params[0])) {
              scope.add(fn.params[0])
              changed = true
            }
            const set = paramTaint.get(fn.key) ?? new Set<number>()
            paramTaint.set(fn.key, set)
            if (!set.has(0)) {
              set.add(0)
              changed = true
            }
          }
        }
      }
    }

    for (const fn of functions) {
      if (returnsTaint.has(fn.key)) continue
      const taintedParams = paramTaint.get(fn.key) ?? new Set<number>()
      const returnsWhole =
        fn.body !== "" &&
        [...fn.body.matchAll(/return\s+([^\n;]+)/g)].some((match) => {
          const expr = match[1] ?? ""
          if (exprTainted(fn.key.slice(0, fn.key.indexOf("::")), expr)) return true
          return fn.params.some((name, index) => taintedParams.has(index) && hasWord(expr, name))
        })
      if (returnsWhole) {
        returnsTaint.add(fn.key)
        changed = true
      }
    }
  }

  const findings: Finding[] = []
  for (const file of files) {
    const scope = localsOf(file.path)
    const fileFns = functions.filter((fn) => fn.key.startsWith(file.path + "::"))
    const taintedNames = new Set(scope)
    for (const fn of fileFns) {
      const indexes = paramTaint.get(fn.key)
      if (!indexes) continue
      for (const index of indexes) if (fn.params[index]) taintedNames.add(fn.params[index])
    }
    const lines = file.code.split("\n")
    lines.forEach((text, index) => {
      const line = index + 1
      const direct = text.match(/\??\.\s*stdout\b/g)
      if (direct) {
        const start = text.search(/\??\.\s*stdout\b/)
        const after = text.slice(start).replace(/^\??\.\s*stdout\b/, "")
        const op = after.match(/^\s*\.\s*([A-Za-z_$][\w$]*)/)?.[1]
        const parses = op !== undefined && PARSING.includes(op)
        const counts = after.match(/^\s*\.\s*length\b/)
        const slices = after.match(/^\s*\[/)
        if (parses || counts || slices) {
          findings.push({ file: file.path, line, name: "stdout", operation: op ?? (counts ? "length" : "index"), text: text.trim() })
        }
      }
      for (const callee of EXTRACTING) {
        if (new RegExp(escape(callee) + "\\s*\\([^)\\n]*\\.stdout\\b").test(text)) {
          findings.push({ file: file.path, line, name: "stdout", operation: callee, text: text.trim() })
        }
        if (
          new RegExp(
            escape(callee) + "\\s*\\([^)\\n]*(?:event\\.result|rawResult|toolResult|result\\.content|result\\.output)\\b",
          ).test(text)
        ) {
          findings.push({ file: file.path, line, name: "result", operation: callee, text: text.trim() })
        }
      }
      const toolResultParse = text.match(
        /(?:textOf|textOfContent)\s*\([^)]*\)\s*\.\s*([A-Za-z_$][\w$]*)/,
      )
      if (toolResultParse && (PARSING.includes(toolResultParse[1]) || toolResultParse[1] === "length")) {
        findings.push({ file: file.path, line, name: "result", operation: toolResultParse[1], text: text.trim() })
      }
      const templateParse = text.match(new RegExp("\\}\\s*\\.\\s*(" + PARSING.join("|") + "|length)\\b"))
      if (templateParse && /\$\{/.test(text)) {
        const inside = [...text.matchAll(/\$\{([^}]*)\}/g)].some(
          (match) =>
            sourceTaint(match[1] ?? "") ||
            [...taintedNames].some((name) => hasWord(match[1] ?? "", name)),
        )
        if (inside) {
          findings.push({ file: file.path, line, name: "template", operation: templateParse[1], text: text.trim() })
        }
      }
      for (const name of taintedNames) {
        const tail = "(?![\\w$])"
        const call = new RegExp("\\b" + escape(name) + tail + "\\s*\\.\\s*([A-Za-z_$][\\w$]*)", "g")
        for (const match of text.matchAll(call)) {
          if (PARSING.includes(match[1])) {
            findings.push({ file: file.path, line, name, operation: match[1], text: text.trim() })
          }
        }
        if (new RegExp("\\b" + escape(name) + tail + "\\s*\\.\\s*length\\b").test(text)) {
          findings.push({ file: file.path, line, name, operation: "length", text: text.trim() })
        }
        if (new RegExp("\\b" + escape(name) + tail + "\\s*\\[").test(text)) {
          findings.push({ file: file.path, line, name, operation: "index", text: text.trim() })
        }
        if (new RegExp("\\.\\.\\.\\s*" + escape(name) + tail).test(text)) {
          findings.push({ file: file.path, line, name, operation: "spread", text: text.trim() })
        }
        if (new RegExp("for\\s*\\([^)]*\\bof\\s+" + escape(name) + tail).test(text)) {
          findings.push({ file: file.path, line, name, operation: "iterate", text: text.trim() })
        }
        for (const callee of EXTRACTING) {
          if (new RegExp(escape(callee) + "\\s*\\(\\s*" + escape(name) + tail).test(text)) {
            findings.push({ file: file.path, line, name, operation: callee, text: text.trim() })
          }
        }
      }
    })
  }
  return findings
}

function codeCalls(code: string, name: string): Array<{ open: number }> {
  const calls: Array<{ open: number }> = []
  const pattern = new RegExp("\\b" + escape(name) + "\\s*\\(", "g")
  for (const match of code.matchAll(pattern)) {
    if (match.index === undefined) continue
    const open = code.indexOf("(", match.index)
    calls.push({ open })
  }
  return calls
}

const root = join(import.meta.dir, "..")
const walk = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return walk(path)
    return entry.name.endsWith(".ts") || entry.name.endsWith(".tsx") ? [path] : []
  })
const headingRead = join(root, "../core/src/sections.ts")
const sources: Source[] = [join(root, "src"), join(root, "../core/src")].flatMap((dir) =>
  walk(dir)
    .filter((path) => path !== headingRead)
    .map((path) => ({ path, code: readFileSync(path, "utf8") })),
)

describe("the no-parse rule", () => {
  test("reads a direct, an aliased, and a helper parse red", () => {
    const direct = scan([
      {
        path: "direct.ts",
        code: 'const r = await run()\nconst x = r.stdout.split("\\n")\n',
      },
    ])
    expect(direct.map((finding) => finding.operation)).toContain("split")

    const aliased = scan([
      {
        path: "aliased.ts",
        code: 'const r = await run()\nconst out = r.stdout\nconst x = out.match(/x/)\n',
      },
    ])
    expect(aliased.map((finding) => finding.operation)).toContain("match")

    const helper = scan([
      {
        path: "helper.ts",
        code: 'function parse(s: string) {\n  return s.split("\\n").length\n}\nparse(r.stdout)\n',
      },
    ])
    expect(helper.map((finding) => finding.operation)).toContain("split")
  })

  test("reads object and class methods, property arrows, callbacks, direct JSON.parse, templates, and the tool-result channel red", () => {
    const ops = (path: string, code: string) => scan([{ path, code }]).map((finding) => finding.operation)

    expect(
      ops("object-method.ts", 'const parser = { lines(text: string) { return text.split("\\n") } }\nparser.lines(r.stdout)\n'),
    ).toContain("split")
    expect(
      ops(
        "class-method.ts",
        'class Parser { parse(text: string) { return text.split("\\n") } }\nconst p = new Parser()\np.parse(r.stdout)\n',
      ),
    ).toContain("split")
    expect(
      ops(
        "property-arrow.ts",
        'const parser = { parse: (text: string) => text.split("\\n") }\nparser.parse(r.stdout)\n',
      ),
    ).toContain("split")
    expect(
      ops(
        "callback.ts",
        'const split = (line: string) => line.split("\\n")\nconst out = [r.stdout].map(split)\n',
      ),
    ).toContain("split")
    expect(ops("direct-json.ts", "const x = JSON.parse(r.stdout)\n")).toContain("JSON.parse")
    expect(ops("template.ts", "const x = `${r.stdout}`.trim()\n")).toContain("trim")
    expect(
      ops(
        "tool-result.ts",
        "const content = textOf(event.result.content)\nconst x = content.slice(0, 160)\n",
      ),
    ).toContain("slice")
    expect(
      ops("tool-result-direct.ts", "const x = textOf(event.result.content).slice(0, 160)\n"),
    ).toContain("slice")
  })

  test("passing the output whole, hashing it, and measuring it are clean", () => {
    const clean = scan([
      {
        path: "clean.ts",
        code: [
          "const r = await run()",
          "const out = r.stdout",
          "sha256(out)",
          "Buffer.byteLength(out)",
          "writeFileSync(path, r.stdout)",
          "log({ bytes: Buffer.byteLength(r.stdout) })",
        ].join("\n"),
      },
    ])
    expect(clean).toEqual([])
  })

  test("the held comparison is the one allowed read into ctx output", () => {
    const allowed = scan([
      {
        path: "allowed.ts",
        code: [
          "const r = await run()",
          'const removed = r.stdout.replace(HELD_LOADER.text, () => "")',
          'const boot = heldSwap(r.stdout, HELD_BOOT_SETUP, "")',
          'const handoff = heldSwap(r.stdout, HELD_HANDOFF, "")',
        ].join("\n"),
      },
    ])
    expect(allowed).toEqual([])

    const forbidden = scan([
      {
        path: "forbidden.ts",
        code: ['const r = await run()', 'const rows = r.stdout.split("\\n")', 'const titled = r.stdout.replace(/\\n/, "")'].join(
          "\n",
        ),
      },
    ])
    expect(forbidden.map((finding) => finding.operation).sort()).toEqual(["replace", "split"])
  })

  test("the adapter and core source contain no parse of a ctx command's output", () => {
    expect(sources.length).toBeGreaterThan(15)
    expect(sources.map((source) => source.path)).toContain(join(root, "src/index.ts"))
    expect(sources.map((source) => source.path)).toContain(join(root, "../core/src/phase.ts"))
    expect(scan(sources)).toEqual([])
  })

  test("the product source dictates no entry, group, or record command", () => {
    for (const source of sources) {
      expect(source.code).not.toContain("--group")
      expect(source.code).not.toContain("ctx unit record")
      expect(source.code).not.toContain("--what=")
    }
  })

  test("the heading read is the second allowed read and lives in one file", () => {
    const code = readFileSync(headingRead, "utf8")
    expect(code).toContain("export function headingBlocks")
    expect(code).toContain("export function sectionOf")
    expect(code).toContain("export function blocksAddressedTo")
    expect(code).toContain('text.split("\\n")')
    expect(code).toContain('lines[index].startsWith("@")')
    expect(code).toContain('lines.slice(start, index).join("\\n")')
    expect(code).toContain("block.heading.split(/\\s+/)")
    expect(code).not.toContain(".trim(")
    expect(code).not.toContain(".match(")
    expect(code).not.toContain(".indexOf(")
    expect(code).not.toContain(".replace(")
    expect(code).not.toContain("JSON.parse")
    expect(code).not.toContain("text.length")
    expect(code).not.toContain("block.text.length")
    expect(readdirSync(join(root, "../core/src"))).toContain("sections.ts")
  })
})
