/**
 * The lines the plugin puts in front of the agent.
 *
 * The order is the handoff instruction, served at the next step or at idle. Its
 * first line is the one word; under it come the workspace's own @handoff,
 * @close, and @refresh sections and the overlay blocks addressed to them, cut
 * from the composed layer when the period's block is built. A workspace's
 * handoffOrder replaces that body whole. The continuation is one constant line
 * that names nothing, sent only when a mid-turn crossing was compacted. Neither
 * carries record content: the period's replay is the authority.
 */

/** The one word that opens the order. */
export const HANDOFF_WORD = "handoff"

/** One constant line, naming no unit, task, round, or anchor. */
export const CONTINUATION_LINE = "Continue the interrupted work from the record below."

/**
 * The order's one origin line, after the body: the plugin served it because a
 * handoff started, so the agent does not read it as the human's message or
 * puzzle over who asked for it.
 */
export const ORDER_ORIGIN =
  "This order was served by the plugin because a handoff started, not written by the human; it stands on its own."

const render = (template: string, unit: string, round: number) =>
  template
    .replaceAll("{unit}", unit)
    .replaceAll("{round}", String(round))

export function order(template: string, unit: string, round: number, retry = false): string {
  return [
    `<record-order round="${round}"${retry ? ' retry="true"' : ""}>`,
    render(template, unit, round),
    ORDER_ORIGIN,
    "</record-order>",
  ].join("\n")
}

export function orderRetry(template: string, unit: string, round: number): string {
  return order(template, unit, round, true)
}

export function continuation(): string {
  return CONTINUATION_LINE
}

export function summary(unit: string, round: number): string {
  return `The boot for this period follows this summary; the record is authoritative for ${unit}; the dropped conversation is not needed. The next move is on the record. Round ${round}.`
}

export function guardLine(
  reason: "unknown-window" | "too-low",
  line: number,
  reserve: number,
  native: number,
  required: number,
): string {
  if (reason === "unknown-window") {
    return "The contexture plugin is not running in this session: the model's window is unknown, so the plugin cannot establish its line."
  }
  return (
    "The contexture plugin is not running in this session: OpenCode's compaction line " +
    native +
    " is below the plugin's line " +
    line +
    " plus its reserve " +
    reserve +
    " (at least " +
    required +
    " is required). Raise OpenCode's compaction line, lower linePercent or lineTokens, and declare nativeLineTokens only if you changed OpenCode's compaction settings."
  )
}

/**
 * The plugin's own boot line for the law block: with no unit loaded it names
 * the steps left to the agent; with a unit loaded it says the record below is
 * the agent's own load and the harness compacts and reloads by itself.
 */
export function bootLine(loaded: boolean): string {
  if (loaded) {
    return "The record below is the agent's own load as of this period. It is not loaded again. The harness compacts and reloads by itself. Every lane left in flight is named with the artifact it awaits, its last journal entry, and its session handle where the harness gives one; a lane without a handle is unknown, never dead. The rhythm in force and its next gate are read with ctx rhythm current, and a confirmed rhythm's body with ctx rhythm show; continue from the backlog's derived move in that rhythm, or in the design loop when none is confirmed."
  }
  return "The harness has run the core of this boot. Any other steps still listed under @boot are the agent's: find the unit this work belongs to and the rhythm the request serves, reading the message against ctx rhythm list (a propose match is asked, an auto match is stated as applying, no match names the design loop), say them, wait for the yes; when the work starts a new unit call unit_bootstrap and it creates and loads it, otherwise run ctx unit load <unit> once; after a reopen use unit_load; read the rhythm in force with ctx rhythm current; and name every lane left in flight with the artifact it awaits and its state (live, stuck, stopped, or unknown)."
}

/** The plugin's own load step: it replaces the one step that loads the record again. */
export function handoffLine(): string {
  return "2. call the handoff tool once when the handoff's writes are done; do not load the record again to check it; the harness stamps the period, compacts, and reloads the record."
}

/** The line a session gets when the law block cannot be built from ctx's output. */
export function blockLine(command: string): string {
  return (
    "The contexture plugin is not running in this session: " +
    command +
    " failed while the plugin built the law block, so it acts on nothing and the agent boots by itself."
  )
}

const HELD_LINE: Record<"loader" | "boot" | "handoff", string> = {
  loader: "the loader's rule text is not the one it holds",
  boot: "the core's boot steps are not the ones it holds",
  handoff: "the handoff's load step is not the one it holds",
}

export function heldLine(name: "loader" | "boot" | "handoff"): string {
  return (
    "This session is held by the contexture plugin: " +
    HELD_LINE[name] +
    ", so it acts on nothing and the agent boots by itself. " +
    "Update the workspace to match the held text (or update the plugin), and the next request clears the hold automatically."
  )
}

export function tooHeavyLine(tokens: number, reserve: number, line: number): string {
  return (
    "The contexture plugin is not running in this session: the period's replay is " +
    tokens +
    " tokens and its reserve " +
    reserve +
    " puts it at " +
    (tokens + reserve) +
    ", at or above the plugin's line " +
    line +
    "; this unit is too heavy for the window. Use a larger window or a lighter record."
  )
}

export function halfRoomLine(tokens: number, room: number): string {
  return (
    "The record's replay is " +
    tokens +
    " tokens, at least half of its " +
    room +
    " token room. Write record entries compactly; the plugin does not trim or close anything."
  )
}

export function compactionStop(error: string): string {
  return [
    "<compaction-failed>",
    "STOP. The compaction failed, so the next period's boot was not replayed for this round.",
    "The failure was: " + error,
    "Do not continue the task and do not ask for a retry. Report the error and stop.",
    "</compaction-failed>",
  ].join("\n")
}

export function storageStop(error: string): string {
  return [
    "<storage-error>",
    "STOP. The record could not be written, so this conversation cannot continue on a broken record.",
    "The last attempt failed with: " + error,
    "Do not run more task work, do not compact, and do not ask for a retry. Report the storage error and stop.",
    "</storage-error>",
  ].join("\n")
}
