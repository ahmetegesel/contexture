import type { LoopRuntime } from "./loop"
import type { Log } from "./log"
import type { Session } from "./state"

/**
 * The handoff tool: the agent's way to say the handoff is written.
 *
 * It accepts only while a handoff is open and a fresh fetch of the record hashes
 * differently from the baseline kept before the order. An unchanged hash is the
 * failed or missing write and refuses with what to write; then it seals the
 * round by building the next period's replay, whose stamp is the last step.
 * Nothing here reads ctx's output beyond hashing the pages whole.
 */

interface HandoffSpec {
  name: string
  description: string
  input: {
    type: "object"
    properties: Record<string, unknown>
    additionalProperties: false
  }
  execute: (input: Record<string, never>, toolContext: { sessionID: string }) => Promise<{ content: string }>
}

export interface HandoffDeps {
  session: Session
  loop: LoopRuntime
  log: Log
  add: (spec: HandoffSpec) => void
}

export function registerHandoff(deps: HandoffDeps): void {
  const { session, loop, log, add } = deps

  add({
    name: "handoff",
    description:
      "Finish the handoff: call once when the handoff's writes are done. The plugin then compacts; a crossing continues you with no user message, and a handoff started with /handoff waits for the human's next message.",
    input: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
    execute: async (_input: Record<string, never>, toolContext: { sessionID: string }) => {
      const sessionID = toolContext.sessionID
      const held = session.held(sessionID)
      if (held !== null) {
        return { content: "Refused: the contexture plugin is not running in this session (" + held + ")." }
      }
      const current = await session.loopFor(sessionID)
      if (!current) return { content: "Refused: this session has no loop state." }
      if (current.state.phase === "handed" || current.state.phase === "compacting") {
        return {
          content:
            "The handoff for round " +
            current.state.round +
            " is already recorded. Stop now: the plugin compacts; a crossing continues you with no user message, and a handoff started with /handoff waits for the human's next message.",
        }
      }
      if (current.state.phase !== "handoff") {
        return { content: "Refused: no handoff is open in this session. Start one with /handoff or cross the line." }
      }
      const unit = await session.unitOf(sessionID)
      if (!unit) return { content: "Refused: no unit is mapped to this session." }
      const baseline = current.state.recordHash
      if (baseline === "") {
        log("handoff-refused", { sessionID, unit, round: current.state.round, reason: "no-baseline" })
        return {
          content:
            "Refused: no record baseline was kept for this handoff, so a write cannot be proven. Stop and report the storage error.",
        }
      }
      const fresh = await loop.recordHash(unit)
      if (!fresh) {
        log("handoff-refused", { sessionID, unit, round: current.state.round, reason: "record-fetch-failed" })
        return {
          content:
            "Refused: the record could not be fetched to check the write, so the handoff cannot be accepted. Stop and report the storage error.",
        }
      }
      log("handoff-check", {
        sessionID,
        unit,
        round: current.state.round,
        baseline,
        fresh: fresh.hash,
        changed: fresh.hash !== baseline,
        pages: fresh.pages,
      })
      if (fresh.hash === baseline) {
        log("handoff-refused", { sessionID, unit, round: current.state.round, reason: "unchanged-hash" })
        return {
          content:
            "Refused: nothing was written. The record hash is unchanged. Write the handoff the law asks for, then call this tool again.",
        }
      }
      const accepted = current.handoff("")
      if (accepted.kind === "refused") return { content: "Refused: " + accepted.reason }
      await session.saveLoop(sessionID, current)
      log("handoff-accepted", {
        sessionID,
        unit,
        round: current.state.round,
        via: "tool",
      })
      try {
        await loop.sealRound(sessionID, current, "handoff-tool")
        return {
          content:
            "Handoff recorded and the next period's replay is built, its stamp last. Stop now: the plugin compacts; a crossing continues you with no user message, and a handoff started with /handoff waits for the human's next message.",
        }
      } catch (error) {
        log("seal-failed", { sessionID, unit, round: current.state.round, error: String(error) })
        await loop.stopOnStorageError(sessionID, current, "seal-failed", error)
        return {
          content:
            "Refused: the record write landed but the period stamp failed: " +
            String(error) +
            ". Stop and report the storage error; the plugin will not compact.",
        }
      }
    },
  })
}
