import { Plugin, usePlugin } from "@opencode/plugin/tui"
import { createMemo } from "solid-js"
import { meterText } from "../../core/src/weight"
import { meterClaim, meterPathFor, readMeterFile, type MeterFile } from "./meter"

/**
 * The meter's TUI half: one footer line, the replay weight against its room.
 *
 * It appends to the prompt footer status row so OpenCode's own indicators stay,
 * and it re-reads the server plugin's reading whenever the session's message
 * list changes. The TUI has no place to ask ctx directly, so the reading file
 * is the channel; the server plugin writes it after every weigh.
 */

function Meter(props: { directory: string; sessionID?: string }) {
  const context = usePlugin()
  const path = meterPathFor(props.directory)
  const tick = createMemo(() => (props.sessionID ? context.data.session.message.list(props.sessionID).length : 0))
  const reading = createMemo<MeterFile | null>(() => {
    tick()
    return readMeterFile(path)
  })
  return (
    <text fg={reading()?.above ? context.theme.text.base : context.theme.text.muted}>
      {meterText(reading())}
    </text>
  )
}

export default Plugin.define({
  id: "contexture.weight",
  setup(context) {
    const directory = context.location?.directory ?? context.data.location.default().directory
    context.ui.slot(meterClaim((input) => <Meter directory={directory} sessionID={input.sessionID} />))
  },
})
