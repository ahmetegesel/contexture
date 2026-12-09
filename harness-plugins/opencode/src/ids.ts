/**
 * The small identity reads the loop needs: the id a synthetic call returns and
 * the order message's id in a compaction request. The text compared is the
 * plugin's own order, never ctx's output; ids are checked for the msg_ prefix
 * the session schema requires.
 */

const isID = (value: unknown): value is string => typeof value === "string" && value.startsWith("msg_")

export function syntheticID(value: unknown): string {
  if (isID(value)) return value
  if (!value || typeof value !== "object") return ""
  const record = value as Record<string, unknown>
  for (const key of ["id", "messageID", "messageId"]) {
    if (isID(record[key])) return record[key]
  }
  const message = record.message
  if (message && typeof message === "object") {
    const nested = (message as Record<string, unknown>).id
    if (isID(nested)) return nested
  }
  return ""
}

const roleOf = (message: unknown): string => {
  if (!message || typeof message !== "object") return ""
  const role = (message as { role?: unknown }).role
  return typeof role === "string" ? role : ""
}

const idOf = (message: unknown): string => {
  if (!message || typeof message !== "object") return ""
  const id = (message as { id?: unknown }).id
  return isID(id) ? id : ""
}

const textOf = (message: unknown): string => {
  if (!message || typeof message !== "object") return ""
  const content = (message as { content?: unknown }).content
  if (typeof content === "string") return content
  if (!Array.isArray(content)) return ""
  return content
    .flatMap((part) => {
      if (!part || typeof part !== "object") return []
      const text = part as { type?: unknown; text?: unknown }
      return text.type === "text" && typeof text.text === "string" ? [text.text] : []
    })
    .join("")
}

export function orderIDOf(
  messages: readonly unknown[],
  orderID: string,
  orderText: string,
): { id: string; source: "loop" | "order-text" | "last-user" | "none" } {
  if (orderID !== "" && messages.some((message) => idOf(message) === orderID)) {
    return { id: orderID, source: "loop" }
  }
  if (orderText !== "") {
    for (let at = messages.length - 1; at >= 0; at--) {
      const message = messages[at]
      if (roleOf(message) !== "user" || textOf(message) !== orderText) continue
      const id = idOf(message)
      if (id !== "") return { id, source: "order-text" }
    }
  }
  for (let at = messages.length - 1; at >= 0; at--) {
    const message = messages[at]
    if (roleOf(message) !== "user") continue
    const id = idOf(message)
    if (id !== "") return { id, source: "last-user" }
  }
  return { id: "", source: "none" }
}
