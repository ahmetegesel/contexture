/**
 * The rework's default order, frozen for its proof.
 *
 * The verifier reads the sessions the rework produced at 902d1233; the product's
 * default order is now the workspace's own law, so this proof keeps the text it
 * actually ran against and is not a verifier of the new order.
 */

export const REWORK_HANDOFF_ORDER = [
  "STOP the task. This is the record handoff, and it is the only work permitted now.",
  "Write the period-end entry with this command, filling the one line with where the work in progress stands and its very next step, anything said or decided that is not yet recorded, and which lanes are out and what each is awaited for:",
  'ctx run ctx unit record {unit} --what="<state and next step; undecided or unrecorded; lanes out and awaited>" --group=handoff',
  "Call the handoff tool once after the command succeeds. If the command failed, fix it and run it again; do not call the tool until it succeeds. Then stop. Do not run ctx unit stamp: the plugin stamps the period.",
].join("\n")
