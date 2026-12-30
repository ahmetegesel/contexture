//! The stored text the core writes into the record: the entries' receipts, a fresh unit's
//! attention, a transfer's pointer, and a lane's recipe. The same bytes in every app; one of the
//! core's three named homes for composed bytes, beside the document model and the wire.

use crate::job::LaneBrief;
use crate::text::q_join;

/// A completed task's receipt: `backlog/<slug>: DONE (<evidence>)`.
pub fn completed_what(slug: &[u8], evidence: &[u8]) -> Vec<u8> {
    q_join(&[b"backlog/", slug, b": DONE (", evidence, b")"])
}

/// A dropped task's receipt: `backlog/<slug>: DROPPED (<reason>)`.
pub fn dropped_what(slug: &[u8], reason: &[u8]) -> Vec<u8> {
    q_join(&[b"backlog/", slug, b": DROPPED (", reason, b")"])
}

/// The reason a drop carries when the job names none.
pub fn default_drop_reason() -> Vec<u8> {
    b"task dropped".to_vec()
}

/// An objective's receipt: `objective reworded from "<old>" to "<new>"`.
pub fn objective_what(previous: &[u8], objective: &[u8]) -> Vec<u8> {
    q_join(&[OBJECTIVE_RECEIPT, previous, b"\" to \"", objective, b"\""])
}

/// The opening of an objective's receipt, the test a live one is found by.
pub const OBJECTIVE_RECEIPT: &[u8] = b"objective reworded from \"";

/// The reason a later rewording closes an earlier objective receipt with.
pub fn reworded_again() -> Vec<u8> {
    b"reworded again".to_vec()
}

/// A fresh unit's A1 attention: the objective and the version-control branch line.
pub fn fresh_unit_attention(objective: &[u8], branch: &[u8]) -> Vec<u8> {
    q_join(&[b"fresh unit; objective: ", objective, b"; git: ", branch])
}

/// A replaced stretch's part label: `<part> (exact stretch)`.
pub fn replace_part_label(part: &[u8]) -> Vec<u8> {
    q_join(&[part, b" (exact stretch)"])
}

/// Added text's part label: `<part> (text added at the end)`.
pub fn add_part_label(part: &[u8]) -> Vec<u8> {
    q_join(&[part, b" (text added at the end)"])
}

/// The part a granular label names: a replace or add label stripped of its suffix, any other
/// label whole.
pub fn base_part_label(part: &[u8]) -> &[u8] {
    if let Some(base) = part.strip_suffix(b" (exact stretch)") {
        base
    } else if let Some(base) = part.strip_suffix(b" (text added at the end)") {
        base
    } else {
        part
    }
}

/// A transfer pointer's WHAT: `moved to unit <target>: <the selector parts, joined by '; '>`.
pub fn transfer_what(target: &[u8], parts: &[Vec<u8>]) -> Vec<u8> {
    q_join(&[
        b"moved to unit ",
        target,
        b": ",
        &crate::model::c_join(parts, b"; "),
    ])
}

/// A transfer pointer's closer reason: `moved to unit <target>`.
pub fn transfer_reason(target: &[u8]) -> Vec<u8> {
    q_join(&[b"moved to unit ", target])
}

/// A lane's recipe, composed from its brief: the header the flags fill, the brief's blocks in
/// the dialect's order, the boundary's five rules, and the boot, journal, and report instructions.
pub fn lane_recipe(brief: &LaneBrief, unit: &[u8], lane: &[u8]) -> Vec<u8> {
    let mut o = q_join(&[
        b"@recipe ",
        lane,
        b"\n  UNIT: ",
        unit,
        b"\n  LANE: ",
        lane,
        b"\n  BRANCH: ",
        &brief.branch,
        b"\n",
    ]);
    if !brief.rhythm.is_empty() {
        o.extend_from_slice(&q_join(&[b"  RHYTHM: ", &brief.rhythm, b"\n"]));
    }
    if !brief.tasks.is_empty() {
        o.extend_from_slice(&q_join(&[b"  TASKS: ", &list(&brief.tasks), b"\n"]));
    }
    if !brief.decisions.is_empty() {
        o.extend_from_slice(&q_join(&[b"  DECISIONS: ", &list(&brief.decisions), b"\n"]));
    }
    o.extend_from_slice(&q_join(&[b"\nGOAL ::\n  ", &brief.goal, b"\n"]));
    if !brief.refs.is_empty() {
        o.extend_from_slice(b"\nREFS ::\n");
        for r in &brief.refs {
            o.extend_from_slice(&q_join(&[b"  ", r, b"\n"]));
        }
    }
    o.extend_from_slice(b"\nSCOPE ::\n");
    for (i, s) in brief.scope.iter().enumerate() {
        let n = (i + 1).to_string();
        o.extend_from_slice(&q_join(&[b"  ", n.as_bytes(), b". ", s, b"\n"]));
    }
    if !brief.facts.is_empty() {
        o.extend_from_slice(b"\nFACTS ::\n");
        for f in &brief.facts {
            o.extend_from_slice(&q_join(&[b"  ", f, b"\n"]));
        }
    }
    if !brief.substrate.is_empty() {
        o.extend_from_slice(&q_join(&[b"\nSUBSTRATE ::\n  ", &brief.substrate, b"\n"]));
    }
    o.extend_from_slice(b"\nBOUNDARY (hard rules) ::\n");
    o.extend_from_slice(&q_join(&[
        b"  1. never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/",
        unit,
        b"/",
        lane,
        b"/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach\n",
    ]));
    o.extend_from_slice(b"  2. every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned\n");
    o.extend_from_slice(&q_join(&[
        b"  3. the record only through ctx: your record writes are your lane journal (ctx lane record ",
        unit,
        b" ",
        lane,
        b") and your report (ctx lane report ",
        unit,
        b" ",
        lane,
        b"), plus only what the write scope adds\n",
    ]));
    o.extend_from_slice(&q_join(&[b"  4. write scope: ", &brief.writes, b"\n"]));
    o.extend_from_slice(b"  5. a decision within this recipe is yours: decide it and journal it; a wall or a decision beyond it is drift: stop and report, never improvise past it\n");
    o.extend_from_slice(&q_join(&[
        b"\nBOOT (read only, before any work) ::\n  the loader's law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); ctx unit load ",
        unit,
        b" until a page reads complete; this recipe (ctx lane show ",
        unit,
        b" ",
        lane,
        b" recipe); every REF it names, and each TASKS and DECISIONS item whole (ctx unit get <path>, the path everything after unit# in the address), since the load carries only the live journal and the open tasks whole. Your first lane journal entry is the load receipt: the refs loaded ride as --ref lines on that entry, never one per line inside the WHAT; an unresolved REF is a brief defect: stop and report it.\n",
    ]));
    o.extend_from_slice(&q_join(&[
        b"\nJOURNAL ::\n  ctx lane record ",
        unit,
        b" ",
        lane,
        b" at action granularity as things happen: every command whose result is not obvious, every claim, decision point, and drift notice; each WHAT carries the action, its result, and why the next step follows; an entry awaiting an act outside the lane carries --thread.\n",
    ]));
    o.extend_from_slice(&q_join(&[
        b"\nREPORT (ctx lane report ",
        unit,
        b" ",
        lane,
        b", the body on stdin; self-sufficient: the dispatcher reads only the report) ::\n  @report ",
        lane,
        b"\n  VERDICT :: done, partial, or drifted, with one line why\n  each section opens at column 0 as <NAME> ::, its text on that line or its body indented two spaces below, so unit#",
        unit,
        b"/lane/",
        lane,
        b"/report/<NAME> resolves it (ctx unit get ",
        unit,
        b"/lane/",
        lane,
        b"/report/<NAME>)\n",
    ]));
    for r in &brief.report {
        o.extend_from_slice(&q_join(&[b"  ", r, b"\n"]));
    }
    o.extend_from_slice(
        b"  The report and the journal land no matter the outcome; return a short summary only.\n",
    );
    o
}

/// The values of a header list, joined by one comma and a blank.
fn list(v: &[Vec<u8>]) -> Vec<u8> {
    crate::model::c_join(v, b", ")
}
