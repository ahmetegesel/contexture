import { describe, expect, test } from "bun:test"
import { placeMessages, type ReplayMessage } from "../src/replay"

/**
 * The fabricated replay goes after the agent's own load, never before it. The
 * load's turn can carry parallel tool calls, and their results are consecutive
 * tool messages: the replay must follow the whole run so every call keeps its
 * result beside it.
 */

const fabricated: ReplayMessage[] = [
  { id: "msg_replay_1a", role: "assistant", content: [{ type: "text", text: "the replay" }] },
  {
    id: "msg_replay_1b",
    role: "tool",
    content: [{ type: "tool-result", id: "call_replay_1", name: "shell", result: { type: "text", value: "page 2" } }],
  },
]

const assistant = (calls: string[]) => ({
  role: "assistant",
  content: calls.map((id) => ({ type: "tool-call", id, name: "shell", input: { command: "ctx " + id } })),
})

const tool = (id: string, text: string) => ({
  role: "tool",
  content: [{ type: "tool-result", id, name: "shell", result: { type: "text", value: text } }],
})

const user = { role: "user", content: [{ type: "text", text: "load the unit" }] }

describe("the replay behind the agent's own load", () => {
  test("a parallel turn places the replay after every result of the run", () => {
    const stored = [assistant(["call_1", "call_2"]), tool("call_1", "page 1"), tool("call_2", "the lane")]
    const placed = placeMessages(stored, fabricated, 0, "call_1")
    expect(placed).not.toBeNull()
    if (placed === null) return
    expect(placed.at).toBe(3)
    expect(placed.messages).toEqual([...stored, ...fabricated])
  })

  test("a single result keeps the placement directly behind it", () => {
    const stored = [assistant(["call_1"]), tool("call_1", "page 1")]
    const placed = placeMessages(stored, fabricated, 0, "call_1")
    expect(placed?.at).toBe(2)
    expect(placed?.messages).toEqual([...stored, ...fabricated])
  })

  test("the stored prefix's split placement also clears the whole run", () => {
    const stored = [user, assistant(["call_1", "call_2"]), tool("call_1", "page 1"), tool("call_2", "the lane")]
    const placed = placeMessages(stored, fabricated, 1, "call_1")
    expect(placed).not.toBeNull()
    if (placed === null) return
    expect(placed.at).toBe(1)
    expect(placed.suffixAt).toBe(5)
    expect(placed.messages).toEqual([user, fabricated[0], stored[1], stored[2], stored[3], fabricated[1]])
  })
})
