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
  execute: (input: I, toolContext: { sessionID: string }) => Promise<{ content: string }>
}

export const heldRefusal = (held: string) =>
  "Refused: the contexture plugin is not running in this session (" + held + ")."

export const noUnitRefusal = () => "Refused: no unit is mapped to this session."

export const laneRefusal = () => "Refused: a lane does not reopen its unit; the dispatcher does."
