/**
 * The plugin's tool spec: the one shape every tool is registered with.
 *
 * It is the editor's input and the tool context, shared so the tools do not
 * carry a copy of the same interface each. The input is unknown until a tool
 * validates it. The refusal lines the tools share live here too, worded once.
 */

export interface ToolSpec<I = unknown> {
  name: string
  description: string
  input: {
    type: "object"
    properties: Record<string, unknown>
    required?: string[]
    additionalProperties: false
  }
  options?: {
    codemode?: boolean
    namespace?: string
  }
  execute: (input: I, toolContext: { sessionID: string }) => Promise<{ content: string }>
}

export const heldRefusal = (held: string) => {
  if (held.startsWith("text-")) {
    const name = held.slice("text-".length)
    return (
      "Refused: this session is held (" +
      held +
      ", " +
      name +
      " text differs), so the contexture plugin acts on nothing. " +
      "Update the workspace to match the held text and send another request to clear the hold, or start a fresh session."
    )
  }
  return (
    "Refused: this session is held (" +
    held +
    "), so the contexture plugin acts on nothing. " +
    "Fix the cause named in the guard line, then start a fresh session."
  )
}

export const noUnitRefusal = () => "Refused: no unit is mapped to this session."

export const laneRefusal = () => "Refused: a lane does not reopen its unit; the dispatcher does."
