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
 * The one plain line a session sees when the plugin is inert on the new
 * record: it takes over nothing there, and OpenCode's own compaction runs as
 * without the plugin, until the plugin is reworked.
 */
export const INERT_LINE =
  "The contexture plugin is inert on the new record until it is reworked: it takes over nothing in this workspace, and OpenCode's own compaction runs as without the plugin."

export function inertLine(): string {
  return INERT_LINE
}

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
/** The boot step the block runs: the setup is already in the block. */
export function bootSetupLine(): string {
  return "1. the harness has placed AGENTS.workspace.md (the shared overlay), AGENTS.local.md (the local amendment), the workspace configuration, the help, and the boot commands in this block; read them there; may amend this order; an overlay address names a base section: replaced or appended; where workspace and local conflict, the workspace wins"
}

/** The boot step the plugin runs: the agent's own load once, or the record itself after a compaction. */
export function bootLoadLine(loaded: boolean): string {
  if (loaded) {
    return "5. the record below is the agent's own load for this period; it is not loaded again; the harness compacts and reloads it; read every page the record carries (the unit, its scopes in hand and waiting, its notes, waits, findings, old entries, the reference units (ref_units) read-only, and the rhythm line)"
  }
  return "5. run ctx unit load <unit> once; the plugin answers that load with pages 2 to the last, the rhythm in force, and the tree's status; read every page the map reports (the unit, its scopes in hand and waiting, its notes, waits, findings, old entries, the reference units (ref_units) read-only, and the rhythm line)"
}

/** The boot step the replay runs: no period is stamped; the first confirmed act writing into the unit sets the rhythm stamp. */
export function bootStampLine(): string {
  return '8. no period is stamped: a boot is a fresh context load, never a turn boundary, and turns inside one working context take no new stamp; the record below is this period\'s load; on the first confirmed act that writes into the unit, pass --rhythm="<name> <N> <GATE>" to set the unit\'s rhythm_stamp and print the next gate'
}

/** The plugin's own load step: it replaces the one step that loads the record again. */
export function handoffLine(): string {
  return "2. the gaps close now, never after compaction, and while the context is still full improve the quality and fix what was missed; ctx unit check <unit> exits clean; then call contexture_handoff once when the handoff's writes are done; do not load the record again to check it; the harness compacts and reloads the record as it stands, with no period stamp."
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
