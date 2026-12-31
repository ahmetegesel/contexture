//! The one renderer of the core's refusals: today's exact sentence made from the refusal's kind
//! and the values it carries, wrapped in its two forms. The command line's form opens with the
//! task verb's words for the address refusals and the function's name otherwise, and ends with the
//! code after the sentence; the data door's form opens with the function's name alone. A storage
//! line carries its own body, so no code is appended to it. The core composes no sentence of its
//! own; this module holds every refusal byte, and its tests pin one for each kind.

use ctx_core::contract::{
    Bytes, Field, Function, ReadCall, Refusal, RefusalKind, SelectorWord, StoreOwnedWrite,
    SweepSegment,
};
use ctx_core::text::{escape, q_join};

/// Which caller's line this is: the command line's label with the code after the sentence, or the
/// data door's function name with none of the verb's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Line,
    Door,
    /// The step-five record commands' line: `refused: <act>: <why>; <next>`, no code suffix and
    /// no function label; the stable code rides the refusal's code field and is not printed.
    Refused,
}

/// The whole line, its newline included.
pub fn line(r: &Refusal, form: Form) -> Vec<u8> {
    if form == Form::Refused {
        if let RefusalKind::RecordCommand { act, why, next } = &r.kind {
            let mut out = if act.is_empty() {
                q_join(&[b"refused: ", why])
            } else {
                q_join(&[b"refused: ", act, b": ", why])
            };
            if !next.is_empty() {
                out.extend_from_slice(b"; ");
                out.extend_from_slice(next);
            }
            out.push(b'\n');
            return out;
        }
    }
    // the rhythm's refusals were the app's bare `ERROR:` lines before the check moved into the
    // core, so they keep that shape, no label and no code
    if bare(r) {
        let mut out = q_join(&[b"ERROR: ", &body(r)]);
        out.push(b'\n');
        return out;
    }
    let mut out = q_join(&[&label(r, form), b": error: ", &body(r)]);
    match &r.kind {
        // the storage's body carries its own code (or the fixed fallback does), as today
        RefusalKind::ReadFailed { .. }
        | RefusalKind::LandingFailed { .. }
        | RefusalKind::SweepFailed { .. } => {}
        _ => {
            out.extend_from_slice(b" (");
            out.extend_from_slice(r.code.as_bytes());
            out.push(b')');
        }
    }
    out.push(b'\n');
    out
}

/// Whether the kind renders today's bare `ERROR:` line with no function label and no code: the
/// rhythm's own refusals of the stamp check, printed by the record verb and by lane create when
/// the check lived at the command line's edge.
fn bare(r: &Refusal) -> bool {
    matches!(r.function, Function::EntryRecord | Function::LaneCreate)
        && matches!(
            r.kind,
            RefusalKind::RhythmMalformed { .. }
                | RefusalKind::RhythmNameMalformed { .. }
                | RefusalKind::RhythmStepMalformed { .. }
                | RefusalKind::RhythmGateMalformed { .. }
                | RefusalKind::NoSuchRhythm { .. }
                | RefusalKind::RhythmDeclares { .. }
                | RefusalKind::RhythmStepMissing { .. }
                | RefusalKind::RhythmStepGate { .. }
        )
}

/// The words a function's refusal line opens with where the loop's own failure has no refusal
/// kind: the store verbs' two words, else the function's protocol name.
pub fn function_label(function: Function) -> Vec<u8> {
    match function {
        Function::StoreCheck => b"store check".to_vec(),
        Function::StoreGet => b"store get".to_vec(),
        Function::StoreList => b"store list".to_vec(),
        Function::StoreSearch => b"store search".to_vec(),
        Function::StorePut => b"store put".to_vec(),
        Function::StoreSet => b"store set".to_vec(),
        Function::StoreDelete => b"store delete".to_vec(),
        // the private store reader's own contract line, as today's commit-framed refusals read
        Function::StoreOwn | Function::StoreDrop | Function::StoreCount => b"ctx _store".to_vec(),
        _ => function.name().to_vec(),
    }
}

/// The line's opening label: the function's name at the door; the store verbs' own two words at
/// the command line, where the task verbs' words stand for an address refusal, and the function's
/// name for every other kind.
pub fn label(r: &Refusal, form: Form) -> Vec<u8> {
    if is_record_write_kind(&r.kind) {
        return b"record.write".to_vec();
    }
    // the door's form is the function's contract name, two words only at the command line
    if form == Form::Door {
        return r.function.name().to_vec();
    }
    match r.function {
        Function::StoreCheck
        | Function::StoreGet
        | Function::StoreList
        | Function::StoreSearch
        | Function::StorePut
        | Function::StoreSet
        | Function::StoreDelete
        | Function::StoreOwn
        | Function::StoreDrop
        | Function::StoreCount => return function_label(r.function),
        _ => {}
    }
    if form == Form::Line && r.function == Function::RhythmShow {
        return b"rhythm show".to_vec();
    }
    // the report's body rule is the command line's own verb at its line; the data door keeps the
    // function's contract name, and every other lane.write_report refusal keeps today's label
    if form == Form::Line
        && matches!(
            r.kind,
            RefusalKind::LaneReportEmpty { .. } | RefusalKind::LaneReportSections { .. }
        )
    {
        return b"lane report".to_vec();
    }
    if let Some(label) = check_label(&r.kind) {
        return label.to_vec();
    }
    if form == Form::Line && is_address(&r.kind) {
        match r.function {
            Function::TaskAdd => return b"task add".to_vec(),
            Function::TaskUpdate => return b"task update".to_vec(),
            Function::EntryRecord => return b"record".to_vec(),
            Function::LaneCreate => return b"lane create".to_vec(),
            Function::LaneRecord => return b"lane record".to_vec(),
            _ => {}
        }
    }
    r.function.name().to_vec()
}

/// The record-write refusals of the declaration rules and the shared write path render under the
/// private door's own label `record.write` in both forms (table 3 1.8).
fn is_record_write_kind(kind: &RefusalKind) -> bool {
    matches!(kind, RefusalKind::RecordWire { .. })
        || matches!(
            kind,
            RefusalKind::StoreGrammar { kind, .. }
                if matches!(
                    kind,
                    ctx_core::store_text::StoreTextKind::NeverFieldChanged { .. }
                        | ctx_core::store_text::StoreTextKind::MoveRefused { .. }
                        | ctx_core::store_text::StoreTextKind::MoveNeedsField { .. }
                        | ctx_core::store_text::StoreTextKind::KindNeverRemoved { .. }
                        | ctx_core::store_text::StoreTextKind::ContainerNotDeclared { .. }
                        | ctx_core::store_text::StoreTextKind::FieldNotDeclaredInContainer { .. }
                )
        )
}

fn is_address(kind: &RefusalKind) -> bool {
    matches!(
        kind,
        RefusalKind::RefTargetMissing { .. }
            | RefusalKind::RefOwnerNotInstalled { .. }
            | RefusalKind::RefOwnerNoGetVerb { .. }
    )
}

/// The label a reference check carries as data: the app's own words for its verb, since the same
/// check serves the task, finding, record, lane, and refs-to verbs.
fn check_label(kind: &RefusalKind) -> Option<&[u8]> {
    match kind {
        RefusalKind::RefCompressed { label, .. }
        | RefusalKind::RefSuggested { label, .. }
        | RefusalKind::RefCheckShape { label, .. }
        | RefusalKind::RefCheckMissing { label, .. }
        | RefusalKind::RefCheckOwnerNotInstalled { label, .. }
        | RefusalKind::RefCheckOwnerNoGetVerb { label, .. } => Some(label.as_slice()),
        _ => None,
    }
}

/// The sentence today's line carries, without label, code, or newline.
pub fn body(r: &Refusal) -> Vec<u8> {
    match &r.kind {
        RefusalKind::MalformedUnit { unit } => q_join(&[b"malformed unit '", unit, b"'"]),
        RefusalKind::MissingUnit => b"missing the unit".to_vec(),
        RefusalKind::MissingTaskSlug => b"missing the task slug".to_vec(),
        RefusalKind::MissingEntrySlug => b"missing the entry slug".to_vec(),
        RefusalKind::MissingRepo => b"missing the repo".to_vec(),
        RefusalKind::MalformedRepo { repo } => q_join(&[b"malformed repo '", repo, b"'"]),
        RefusalKind::MissingLane => b"missing the lane".to_vec(),
        RefusalKind::MalformedLane { lane } => q_join(&[b"malformed lane '", lane, b"'"]),
        RefusalKind::LaneGetTakes { artifact } => q_join(&[
            b"lane.get takes recipe, journal, or report: '",
            artifact,
            b"'",
        ]),
        RefusalKind::LaneNotFound { lane, unit } => q_join(&[
            b"lane '",
            lane,
            b"' not found in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::LaneExists { lane, unit } => q_join(&[
            b"lane '",
            lane,
            b"' already exists in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::LaneStarted { lane } => q_join(&[
            b"lane '",
            lane,
            b"' is started; lane.create replace moves only from an unstarted lane; a started lane takes a new lane",
        ]),
        RefusalKind::LaneCreateMode { argument } => q_join(&[
            b"lane.create takes the mode replace: '",
            argument,
            b"'",
        ]),
        RefusalKind::LaneEntryExists { lane, slug, unit } => q_join(&[
            b"lane entry '",
            lane,
            b"/",
            slug,
            b"' already exists in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::MalformedLaneSlug { slug } => q_join(&[b"malformed slug '", slug, b"'"]),
        RefusalKind::LaneReportEmpty { lane } => q_join(&[
            b"the report of lane ",
            lane,
            b" is empty; a report is never empty, and it carries the sections its recipe names",
        ]),
        // each clause is named only when its list holds a section, so a one-list refusal reads as
        // one clause; the names keep the recipe's order, joined by a comma and a blank
        RefusalKind::LaneReportSections {
            lane,
            missing,
            empty,
        } => {
            let mut body = q_join(&[b"the report of lane ", lane]);
            if !missing.is_empty() {
                body.extend_from_slice(b" lacks the sections ");
                body.extend_from_slice(&names_of(missing));
            }
            if !empty.is_empty() {
                if missing.is_empty() {
                    body.extend_from_slice(b" leaves the sections ");
                } else {
                    body.extend_from_slice(b" and leaves ");
                }
                body.extend_from_slice(&names_of(empty));
                body.extend_from_slice(b" empty");
            }
            body.extend_from_slice(
                b", as its recipe names them; each opens at column 0 as NAME :: with its content",
            );
            body
        }
        RefusalKind::UnitNotFound { unit } => q_join(&[b"unit '", unit, b"' not found"]),
        RefusalKind::JournalMissing { unit } => q_join(&[
            b"artifact 'journal' not found in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::UnitClosed { unit } => q_join(&[
            b"unit '",
            unit,
            b"' is CLOSED; a closed unit takes no writes",
        ]),
        RefusalKind::MissingPayloadKey { key } => q_join(&[b"missing payload key ", key]),
        RefusalKind::TakesOneLine { field } => q_join(&[field_name(*field), b" takes one line"]),
        RefusalKind::HoldsCarriageReturn { field } => {
            q_join(&[field_name(*field), b" holds a carriage return"])
        }
        RefusalKind::RefShortForm { reference } => q_join(&[
            b"malformed ref '",
            &escape(reference),
            b"': a reference is a full address <owner>#<path>",
        ]),
        RefusalKind::RefBrokenShape { reference } => q_join(&[
            b"malformed ref '",
            &escape(reference),
            b"': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes",
        ]),
        RefusalKind::RefCompressed {
            value, unit, rest, ..
        } => q_join(&[
            b"malformed ref '",
            &escape(value),
            b"': a compressed view form; a reference is a full address <owner>#<path>; write unit#",
            unit,
            b"/",
            rest,
        ]),
        RefusalKind::RefSuggested { value, full, .. } => q_join(&[
            b"malformed ref '",
            &escape(value),
            b"': a reference is a full address <owner>#<path>; write ",
            full,
        ]),
        RefusalKind::RefCheckShape { value, .. } => q_join(&[
            b"malformed ref '",
            &escape(value),
            b"': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes",
        ]),
        RefusalKind::RefCheckMissing { reference, .. } => {
            q_join(&[b"ref '", reference, b"': target not found"])
        }
        RefusalKind::RefCheckOwnerNotInstalled {
            reference, owner, ..
        } => q_join(&[
            b"ref '",
            reference,
            b"': owner '",
            owner,
            b"' is not installed",
        ]),
        RefusalKind::RefCheckOwnerNoGetVerb {
            reference, owner, ..
        } => q_join(&[
            b"ref '",
            reference,
            b"': owner '",
            owner,
            b"' has no get verb",
        ]),
        RefusalKind::MalformedListCount { key } => {
            q_join(&[b"malformed list count ", key, b".count"])
        }
        RefusalKind::MalformedClosersCount => b"malformed closers.count".to_vec(),
        RefusalKind::ListLacksElement { key, element } => q_join(&[
            b"the list ",
            key,
            b" lacks element ",
            element.to_string().as_bytes(),
        ]),
        RefusalKind::RefTargetMissing { reference } => {
            q_join(&[b"ref '", reference, b"': target not found"])
        }
        RefusalKind::RefOwnerNotInstalled { reference, owner } => q_join(&[
            b"ref '",
            reference,
            b"': owner '",
            owner,
            b"' is not installed",
        ]),
        RefusalKind::RefOwnerNoGetVerb { reference, owner } => q_join(&[
            b"ref '",
            reference,
            b"': owner '",
            owner,
            b"' has no get verb",
        ]),
        RefusalKind::AnchorMalformed { anchor } => q_join(&[
            b"the state's current_anchor '",
            anchor,
            b"' is not A<N>",
        ]),
        RefusalKind::TaskExists { slug, unit } => q_join(&[
            b"task '",
            slug,
            b"' already exists in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::TaskNotFound { slug, unit } => q_join(&[
            b"task '",
            slug,
            b"' not found in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::Transition {
            slug,
            status,
            allowed,
            verb,
        } => transition(b"task", slug, status, allowed, verb),
        RefusalKind::UnitTransition {
            unit,
            status,
            allowed,
        } => transition(
            b"unit",
            unit,
            status,
            std::slice::from_ref(allowed),
            r.function.name(),
        ),
        RefusalKind::DateMalformed => b"date takes YYYY-MM-DD".to_vec(),
        RefusalKind::ObjectiveUnchanged => b"the objective is unchanged".to_vec(),
        RefusalKind::DropInProgress { slug } => q_join(&[
            b"task '",
            slug,
            b"' is IN_PROGRESS; task.drop moves only from TODO or DONE; reopen an IN_PROGRESS task before dropping it",
        ]),
        RefusalKind::ListStatus { status } => q_join(&[
            b"task.list takes TODO, IN_PROGRESS, DONE, or all: '",
            status,
            b"'",
        ]),
        RefusalKind::MalformedSlug { slug } => q_join(&[b"malformed task slug '", slug, b"'"]),
        RefusalKind::UnitExists { unit } => q_join(&[b"unit '", unit, b"' already exists"]),
        RefusalKind::MalformedReposCount => b"malformed list count repos.count".to_vec(),
        RefusalKind::ReposLacksElement { element } => q_join(&[
            b"the list repos lacks element ",
            element.to_string().as_bytes(),
        ]),
        RefusalKind::UnexpectedArgument { argument } => {
            q_join(&[b"unexpected argument '", argument, b"'"])
        }
        RefusalKind::UnknownOption { argument } => {
            q_join(&[b"unknown option '", argument, b"'"])
        }
        RefusalKind::SearchLimit { value } => q_join(&[
            b"--limit takes a number, 0 for every result: '",
            value,
            b"'",
        ]),
        RefusalKind::SearchEntity { value } => q_join(&[
            b"unknown entity type '",
            value,
            b"' (session, task, entry, finding, lane, lane_entry, all)",
        ]),
        RefusalKind::SearchModeMalformed { value } => {
            q_join(&[b"malformed mode '", value, b"'"])
        }
        RefusalKind::SearchModeUnsupported { mode } => q_join(&[
            b"mode '",
            mode,
            b"' is not supported; answerable modes: exact",
        ]),
        RefusalKind::SearchQueryEmpty => b"the search query is empty".to_vec(),
        RefusalKind::MalformedGroup { argument } => {
            q_join(&[b"malformed group in '", argument, b"'"])
        }
        RefusalKind::RefsToTakesTarget => b"session.refs_to takes the target and an optional all".to_vec(),
        RefusalKind::RefsToTakesAll { argument } => q_join(&[
            b"session.refs_to takes all or nothing after the target: '",
            argument,
            b"'",
        ]),
        RefusalKind::MalformedTarget { target } => {
            q_join(&[b"malformed target '", target, b"'"])
        }
        RefusalKind::EntryExists { slug, unit } => q_join(&[
            b"entry '",
            slug,
            b"' already exists in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::EntryNotFound { slug, unit } => q_join(&[
            b"entry '",
            slug,
            b"' not found in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::MalformedEntrySlug { slug } => {
            q_join(&[b"malformed slug '", slug, b"'"])
        }
        RefusalKind::MalformedFindingName { name } => {
            q_join(&[b"malformed finding NAME '", name, b"'"])
        }
        RefusalKind::MissingFindingName => b"missing the finding NAME".to_vec(),
        RefusalKind::FindingExists { name, unit } => q_join(&[
            b"finding '",
            name,
            b"' already exists in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::FindingNotFound { name, unit } => q_join(&[
            b"finding '",
            name,
            b"' not found in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::FindingListWord { word } => q_join(&[
            b"finding.list takes active or all: '",
            word,
            b"'",
        ]),
        RefusalKind::SupersedesName { name } => {
            q_join(&[b"supersedes takes a finding NAME: '", name, b"'"])
        }
        RefusalKind::SupersedeArgs => b"finding.supersede takes the unit, OLD, and NEW".to_vec(),
        RefusalKind::KnowledgeValue => b"knowledge takes true or false".to_vec(),
        RefusalKind::EpochMalformed => b"epoch takes digits".to_vec(),
        RefusalKind::CloserKind { index } => q_join(&[
            b"closers.",
            index.to_string().as_bytes(),
            b".kind takes CLOSES or SUPERSEDES",
        ]),
        RefusalKind::CloserNoTarget { index } => q_join(&[
            b"closers.",
            index.to_string().as_bytes(),
            b" names no target",
        ]),
        RefusalKind::CloserVerdict => {
            b"closers verdict takes done, superseded, dropped, folded, harvested, or discarded"
                .to_vec()
        }
        RefusalKind::CloserReasonParenthesis => {
            b"closers reason holds a parenthesis".to_vec()
        }
        RefusalKind::CloserVerdictWithoutReason { index } => q_join(&[
            b"closers.",
            index.to_string().as_bytes(),
            b" carries a verdict without a reason",
        ]),
        RefusalKind::CloserTargetShape { index, target } => q_join(&[
            b"closers.",
            index.to_string().as_bytes(),
            b" target '",
            target,
            b"' is not a date-slug",
        ]),
        RefusalKind::CloserTargetMissing { target, unit } => q_join(&[
            b"entry '",
            target,
            b"' not found in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::CloserFlagged { target, verdict } => q_join(&[
            b"closer target ",
            target,
            b" carries KNOWLEDGE: true; close it harvested (with a --ref to the finding it landed) or discarded, not ",
            verdict,
        ]),
        RefusalKind::HarvestRefMissing => {
            b"a harvested closer needs a --ref naming the finding it landed, unit#<unit>/finding/<NAME>"
                .to_vec()
        }
        RefusalKind::RhythmMalformed { value } => q_join(&[
            b"RHYTHM malformed: ",
            value,
            b" (the shape: <name> <N> <GATE>)",
        ]),
        RefusalKind::RhythmNameMalformed { name } => {
            q_join(&[b"RHYTHM name malformed: ", name])
        }
        RefusalKind::RhythmStepMalformed { step } => {
            q_join(&[b"RHYTHM step malformed: ", step])
        }
        RefusalKind::RhythmGateMalformed { gate } => {
            q_join(&[b"RHYTHM gate malformed: ", gate])
        }
        RefusalKind::RhythmShowName { name } => {
            q_join(&[b"malformed rhythm name '", name, b"'"])
        }
        RefusalKind::NoSuchRhythm { name } => q_join(&[
            b"no such rhythm: ",
            name,
            b" (ctx rhythm list names them)",
        ]),
        RefusalKind::RhythmDeclares { name, declared } => q_join(&[
            b"RHYTHM ",
            name,
            b" declares @rhythm ",
            declared,
            b"; a rhythm's file name and its @rhythm line must agree",
        ]),
        RefusalKind::RhythmStepMissing { step, name } => {
            q_join(&[b"RHYTHM step ", step, b" not in ", name])
        }
        RefusalKind::RhythmStepGate {
            step,
            name,
            reads,
            gate,
        } => q_join(&[
            b"RHYTHM step ",
            step,
            b" of ",
            name,
            b" reads ",
            reads,
            b", not ",
            gate,
        ]),
        RefusalKind::ReadFailed { call, line, .. } => storage_body(*call, line),
        RefusalKind::RepeatedLack { lack } => q_join(&[
            b"the job asked again for a lack already answered: ",
            lack,
        ]),
        RefusalKind::LandingFailed { line } => landing_body(r.function, line),
        RefusalKind::OutOfTurn { key } => q_join(&[
            b"the plan writes '",
            key,
            b"' outside the units whose turn the job named",
        ]),
        RefusalKind::OutOfNamespace { namespace } => q_join(&[
            b"the plan writes in namespace '",
            namespace,
            b"' outside the namespace whose turn the job named",
        ]),
        RefusalKind::MalformedSelector { what, value } => {
            q_join(&[b"malformed ", selector_word(*what), b" '", value, b"'"])
        }
        RefusalKind::TransferNoSelector => {
            b"unit.transfer takes at least one selector: a task, a finding, an entry, or a group"
                .to_vec()
        }
        RefusalKind::TransferSameUnit { unit } => {
            q_join(&[b"the source and the target are the same unit '", unit, b"'"])
        }
        RefusalKind::TransferDoneTask { slug } => q_join(&[
            b"task '",
            slug,
            b"' is DONE; unit.transfer moves only from an open status, every status but DONE",
        ]),
        RefusalKind::TransferChain { name, unit } => q_join(&[
            b"finding '",
            name,
            b"' is in a supersession chain in unit '",
            unit,
            b"'; unit.transfer moves only a finding that neither supersedes nor is superseded",
        ]),
        RefusalKind::TransferClosedEntry { slug, unit } => q_join(&[
            b"entry '",
            slug,
            b"' is closed in unit '",
            unit,
            b"'; unit.transfer moves only open entries",
        ]),
        RefusalKind::TransferLegacyDuplicate { slug, unit } => q_join(&[
            b"entry '",
            slug,
            b"' is a legacy duplicate in unit '",
            unit,
            b"'; unit.transfer moves only an entry whose slug the journal holds once",
        ]),
        RefusalKind::TransferEmptyGroup { group, unit } => q_join(&[
            b"group '",
            group,
            b"' selects no open entry in unit '",
            unit,
            b"'",
        ]),
        RefusalKind::UnitAnchorMalformed { unit, anchor } => q_join(&[
            b"unit '",
            unit,
            b"': the state's current_anchor '",
            anchor,
            b"' is not A<N>",
        ]),
        RefusalKind::SweepUndeclared => b"the installed unit declaration does not declare the state unsearched, so the sweep would take every unit's state for a key outside the document rules; it swept nothing (install the whole unit module first)".to_vec(),
        RefusalKind::SweepDeclarationUnreadable => b"the installed unit declaration cannot be read, so the sweep cannot rule out taking the states; it swept nothing".to_vec(),
        RefusalKind::SweepShadowed {
            segment,
            namespace,
            count,
        } => {
            let name = sweep_name(segment);
            let keys = if *count == 1 {
                b"1 key".to_vec()
            } else {
                q_join(&[count.to_string().as_bytes(), b" keys"])
            };
            let mut prefix = sweep_what(segment);
            prefix.extend_from_slice(b": key prefix '");
            prefix.extend_from_slice(name);
            prefix.extend_from_slice(b"/' is held in both roots of namespace '");
            prefix.extend_from_slice(namespace);
            prefix.extend_from_slice(
                b"', so the sweep would take the deprecated root's copy of ",
            );
            prefix.extend_from_slice(&keys);
            prefix.extend_from_slice(
                b" the root holds too; it swept nothing of it (ctx unit migrate refuses it too)",
            );
            prefix
        }
        RefusalKind::SweepFailed { segment, line, .. } => {
            let mut out = sweep_what(segment);
            out.extend_from_slice(b": ");
            out.extend_from_slice(line);
            out
        }
        RefusalKind::StoreContainerAbsent { container } => {
            q_join(&[b"container '", container, b"' is not declared"])
        }
        RefusalKind::StoreContainerDropped { container } => {
            q_join(&[b"container '", container, b"' is dropped"])
        }
        RefusalKind::StoreContainerDeclared { container } => q_join(&[
            b"container '",
            container,
            b"' is already declared (set containers/",
            container,
            b" changes it)",
        ]),
        RefusalKind::StoreContainerAlreadyDropped { container } => {
            q_join(&[b"container '", container, b"' is already dropped"])
        }
        RefusalKind::StoreContainerOwned {
            container,
            owner,
            write,
        } => {
            let asked: &[u8] = match write {
                StoreOwnedWrite::Change => b"change",
                StoreOwnedWrite::Delete => b"delete",
            };
            let tail: &[u8] = match write {
                StoreOwnedWrite::Change => b"; its extension declares it)",
                StoreOwnedWrite::Delete => b"; its extension answers for it)",
            };
            let mut out = q_join(&[
                b"container '",
                container,
                b"' is owned by extension '",
                owner,
                b"' (a user write cannot ",
                asked,
                b" it",
            ]);
            out.extend_from_slice(tail);
            out
        }
        RefusalKind::StoreReaderOwned { container, owner } => {
            let who = if owner.is_empty() {
                b"a workspace container".to_vec()
            } else {
                q_join(&[b"owned by extension '", owner, b"'"])
            };
            q_join(&[
                b"container '",
                container,
                b"' is ",
                &who,
                b" (choose another name: --as=container:",
                container,
                b"=<alias>)",
            ])
        }
        RefusalKind::StoreReaderNotOwned { container, held } => {
            let who = if held.is_empty() {
                b"a workspace container".to_vec()
            } else {
                q_join(&[b"owned by extension '", held, b"'"])
            };
            q_join(&[
                b"container '",
                container,
                b"' is ",
                &who,
                b" (its owning extension answers for it)",
            ])
        }
        RefusalKind::StoreFieldKept { field } => q_join(&[
            b"field '",
            field,
            b"' is not declared (the store keeps it)",
        ]),
        RefusalKind::StoreDeclarationUnreadable => b"cannot read the declaration whole".to_vec(),
        RefusalKind::StoreRecordMissing { container, id } => {
            q_join(&[b"record '", container, b"/", id, b"' not found"])
        }
        RefusalKind::StoreRecordRetired { container, id } => q_join(&[
            b"record '",
            container,
            b"/",
            id,
            b"' is retired (a deleted id is never handed out again)",
        ]),
        RefusalKind::StoreWriteContainerAbsent { container } => q_join(&[
            b"container '",
            container,
            b"' is not declared (put containers/",
            container,
            b" declares it)",
        ]),
        RefusalKind::StoreWriteContainerDropped { container } => q_join(&[
            b"container '",
            container,
            b"' is dropped (put containers/",
            container,
            b" declares it again)",
        ]),
        RefusalKind::StoreGeneratedTakesNoId { container } => q_join(&[
            b"container '",
            container,
            b"' mints its ids (generated): put ",
            container,
            b" takes no id",
        ]),
        RefusalKind::StoreGivenTakesId { container } => q_join(&[
            b"container '",
            container,
            b"' takes given ids: put ",
            container,
            b"/<id>",
        ]),
        RefusalKind::StoreRecordExists { container, id } => {
            q_join(&[b"record '", container, b"/", id, b"' already exists"])
        }
        RefusalKind::StoreRecordExistsAs {
            container,
            id,
            twin,
        } => q_join(&[
            b"record '",
            container,
            b"/",
            id,
            b"' already exists as '",
            container,
            b"/",
            twin,
            b"' (ids are unique whatever their case)",
        ]),
        RefusalKind::StoreIdRetired { container, id } => q_join(&[
            b"id '",
            id,
            b"' is retired in container '",
            container,
            b"' (a deleted id is never handed out again)",
        ]),
        RefusalKind::StoreNoFreeId { container } => q_join(&[
            b"no free id drawn for container '",
            container,
            b"' in 50 draws",
        ]),
        RefusalKind::StoreRefLacks { item } => q_join(&[
            b"field 'ref' holds no item '",
            &escape(item),
            b"'",
        ]),
        RefusalKind::StoreMalformedId { id } => q_join(&[
            b"malformed id '",
            &escape(id),
            b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
        ]),
        RefusalKind::StoreFilterEmpty { field } => {
            q_join(&[b"field '", field, b"': an empty filter value"])
        }
        RefusalKind::StoreFilterUndeclared { field, container } => q_join(&[
            b"field '",
            &escape(field),
            b"' is not declared in container '",
            container,
            b"'",
        ]),
        RefusalKind::StoreFilterBlock { field } => q_join(&[
            b"field '",
            &escape(field),
            b"' is a block field: a filter takes line fields (search finds block text)",
        ]),
        RefusalKind::StoreFilterSet { field, value, set } => q_join(&[
            b"field '",
            &escape(field),
            b"': '",
            &escape(value),
            b"' is not one of ",
            set,
        ]),
        RefusalKind::StoreModeCannot { mode, names } => q_join(&[
            b"mode '",
            &escape(mode),
            b"' cannot answer the store (it answers: ",
            &names_of(names),
            b")",
        ]),
        RefusalKind::StoreNoLiveContainer { container, live } => q_join(&[
            b"container '",
            &escape(container),
            b"' is not a live container (live: ",
            &list_of(live),
            b")",
        ]),
        RefusalKind::StoreNoLiveType { etype, live } => q_join(&[
            b"type '",
            &escape(etype),
            b"' names no live container (the store's types are its containers: ",
            &list_of(live),
            b")",
        ]),
        RefusalKind::StoreSearchMalformed => b"the storage layer answered a malformed search".to_vec(),
        RefusalKind::StoreGrammar { kind, line } => store_text_body(kind, *line),
        RefusalKind::RecordWire { item, problem } => {
            use ctx_core::contract::RecordWireProblem as P;
            let message = match problem {
                P::EmptyRequest => b"a request carries at least one item".to_vec(),
                P::UnknownItem { word } => q_join(&[
                    b"unknown item '",
                    &escape(word),
                    b"' (record or remove)",
                ]),
                P::RecordMissingPiece => {
                    b"a record names its container, address, and fields".to_vec()
                }
                P::RemovalMissingPiece => b"a removal names its container and address".to_vec(),
                P::MalformedField { line } => {
                    q_join(&[b"malformed record line ", line.to_string().as_bytes()])
                }
                P::DuplicateHeader { raw } => {
                    q_join(&[b"duplicate line '", &escape(raw), b"'"])
                }
                P::StrayHeader { raw } | P::StrayLine { raw } => {
                    q_join(&[b"stray line '", &escape(raw), b"'"])
                }
                P::UnexpectedHeader { raw, removal } | P::UnexpectedLine { raw, removal } => {
                    if *removal {
                        q_join(&[b"line '", &escape(raw), b"' does not belong to a removal"])
                    } else {
                        q_join(&[b"line '", &escape(raw), b"' does not belong to a record"])
                    }
                }
                P::MalformedCondition { value } => q_join(&[
                    b"malformed if-version '",
                    &escape(value),
                    b"' (name a version or absent)",
                ]),
                P::MalformedHow { value } => q_join(&[
                    b"how takes changed, wrong, or not_said: '",
                    &escape(value),
                    b"'",
                ]),
                P::RemovalNoReason => b"a removal carries its reason".to_vec(),
                P::RepeatedAddress {
                    address,
                    first_item,
                } => q_join(&[
                    b"address '",
                    &escape(address),
                    b"' repeats item ",
                    first_item.to_string().as_bytes(),
                ]),
            };
            if *item == 0 {
                message
            } else {
                q_join(&[
                    b"item ",
                    item.to_string().as_bytes(),
                    b": ",
                    &message,
                ])
            }
        }
        RefusalKind::RecordMechanicalField { field } => q_join(&[
            b"field '",
            &escape(field),
            b"' is filled by the shared logic",
        ]),
        RefusalKind::RecordMalformedCondition { value } => q_join(&[
            b"malformed if-version '",
            &escape(value),
            b"' (name a version or absent)",
        ]),
        RefusalKind::RecordVersionConflict {
            record,
            expected,
            found,
        } => q_join(&[
            b"'",
            &escape(record),
            b"' stands at version ",
            found.to_string().as_bytes(),
            b", not ",
            expected.to_string().as_bytes(),
        ]),
        RefusalKind::RecordNotFound { record } => {
            q_join(&[b"record '", &escape(record), b"' not found"])
        }
        RefusalKind::RecordAlreadyExists { record, version } => q_join(&[
            b"record '",
            &escape(record),
            b"' already exists at version ",
            version.to_string().as_bytes(),
        ]),
        RefusalKind::RecordRemovedNameReused { record, why } => q_join(&[
            b"'",
            &escape(record),
            b"' was removed: ",
            &escape(why),
            b"; a removed name is never reused",
        ]),
        RefusalKind::RecordRemovalNoReason => b"a removal carries its reason".to_vec(),
        RefusalKind::RecordStretchMissing { part } => {
            q_join(&[b"the text to replace is not in ", &escape(part)])
        }
        RefusalKind::RecordStretchRepeated { part } => {
            q_join(&[b"the text to replace stands more than once in ", &escape(part)])
        }
        RefusalKind::RecordCommand { why, .. } => why.clone(),
        RefusalKind::Config { kind } => config_body(kind),
    }
}

/// The configuration family's sentence for one kind: the schema grammar's words, the file
/// faults, and the key checks, exactly as the app printed them before the decision moved into
/// the core. The label and the code are the caller's; this function makes the body alone.
pub fn config_body(kind: &ctx_core::config::ConfigKind) -> Vec<u8> {
    use ctx_core::config::ConfigKind as C;
    match kind {
        C::UnknownNamespace { namespace } => q_join(&[
            b"unknown configuration namespace '",
            namespace,
            b"'",
        ]),
        C::DriverCollision { driver, key } => q_join(&[
            b"driver '",
            driver,
            b"' config key 'storage.",
            key,
            b"' collides with an existing storage key",
        ]),
        C::SchemaUnreadable { .. } => b"cannot read schema file".to_vec(),
        C::SchemaNul { .. } => b"schema file contains a NUL byte".to_vec(),
        C::Schema { kind, .. } => schema_body(kind),
        C::ConfigUnreadable => b"cannot read the workspace configuration".to_vec(),
        C::ConfigNul => b"the workspace configuration contains a NUL byte".to_vec(),
        C::ConfigNotUtf8 => b"the workspace configuration is not valid UTF-8".to_vec(),
        C::ConfigMalformedQuoted { key, line } => {
            let n = line.to_string();
            q_join(&[
                b"malformed quoted value for key '",
                key,
                b"' at line ",
                n.as_bytes(),
            ])
        }
        C::LoadPackageRetired { key, .. } => q_join(&[
            b"'",
            key,
            b"' is retired by the extension rename; run 'ctx migrate' to rewrite package.<name> lines as extension.<name>",
        ]),
        C::GetPackageRetired => b"'package.' is retired by the extension rename; run 'ctx migrate' to rewrite package.<name> lines as extension.<name>".to_vec(),
        C::GetExtensionManaged => {
            b"extension declarations are managed by 'ctx extension list'".to_vec()
        }
        C::GetCatalogManaged => {
            b"catalog declarations are managed by 'ctx extension catalog list'".to_vec()
        }
        C::GetNeedsDot { key } => q_join(&[
            b"expected <namespace>.<key>, got '",
            key,
            b"'",
        ]),
        C::GetMalformed { key } => q_join(&[b"malformed configuration key '", key, b"'"]),
        C::GetUnknownKey { key } => q_join(&[b"unknown configuration key '", key, b"'"]),
        C::GetUnset { key } => q_join(&[b"configuration key '", key, b"' is not set"]),
        C::WriteKeyEmpty { .. } => b"configuration key cannot be empty".to_vec(),
        C::WriteKeyPlain { key: name, fault } => {
            q_join(&[b"key '", name, b"' ", &plain_body(fault)])
        }
        C::WriteKeyMalformed { key } => q_join(&[b"malformed configuration key '", key, b"'"]),
        C::WriteValueEmpty { key } => {
            q_join(&[b"empty value for key '", key, b"' (use unset to remove a key)"])
        }
        C::WriteValuePlain { key: name, fault } => {
            q_join(&[b"value for '", name, b"' ", &plain_body(fault)])
        }
        C::WriteUnknownKey { key } => q_join(&[b"unknown configuration key '", key, b"'"]),
        C::WriteRequiredUnset { key } => {
            q_join(&[b"cannot unset required configuration key '", key, b"'"])
        }
        C::WriteValueSchema { key: name, fault } | C::WriteValueInvalid { key: name, fault } => {
            q_join(&[b"key '", name, b"': ", &value_body(fault)])
        }
        C::HookDriverManaged => b"storage.driver belongs to the driver extension lifecycle: install a driver extension (ctx extension install <extension>) or uninstall it (ctx extension uninstall <extension>) to change it".to_vec(),
        C::HookMoveHeld => {
            b"storage is being moved to another driver; retry after the move ends".to_vec()
        }
        C::HookListingFailed { driver } => q_join(&[
            b"the declaration listing failed, so whether the driver '",
            driver,
            b"' holds data cannot be read",
        ]),
        C::HookHoldsData { key, driver, pkg } => q_join(&[
            b"storage.",
            key,
            b" belongs to the driver '",
            driver,
            b"', which holds data; to change it, uninstall its extension (ctx extension uninstall ",
            pkg,
            b"), then install it again with the new setting (ctx extension install ",
            pkg,
            b" --driver-config=",
            key,
            b"=<value>)",
        ]),
        C::HookNamespaceNoKeys { namespace, driver } => q_join(&[
            b"listing the namespace '",
            namespace,
            b"' through the driver '",
            driver,
            b"' answered no key list, so whether it holds data cannot be read",
        ]),
    }
}

/// The writer's plain fault's sentence.
fn plain_body(fault: &ctx_core::config::PlainFault) -> Vec<u8> {
    use ctx_core::config::PlainFault as P;
    match fault {
        P::CarriageReturn => b"holds a carriage return".to_vec(),
        P::Newline => b"holds a newline".to_vec(),
        P::NotUtf8 => b"is not valid UTF-8".to_vec(),
    }
}

/// The schema grammar's sentence for one fault.
fn schema_body(kind: &ctx_core::config::schema::SchemaKind) -> Vec<u8> {
    use ctx_core::config::schema::SchemaKind as K;
    let key = |key: &[u8]| q_join(&[b"key '", key, b"': "]);
    match kind {
        K::CarriageReturn { line } => {
            let n = line.to_string();
            q_join(&[b"line ", n.as_bytes(), b" holds a carriage return"])
        }
        K::NotUtf8 { line } => {
            let n = line.to_string();
            q_join(&[b"line ", n.as_bytes(), b" is not valid UTF-8"])
        }
        K::OrphanDescription { line } => {
            let n = line.to_string();
            q_join(&[
                b"line ",
                n.as_bytes(),
                b": orphaned description line with no preceding key",
            ])
        }
        K::EmptyDescription { line, key: name } => {
            let n = line.to_string();
            q_join(&[
                b"line ",
                n.as_bytes(),
                b": empty description line for key '",
                name,
                b"'",
            ])
        }
        K::UnexpectedIndent { line } => {
            let n = line.to_string();
            q_join(&[
                b"line ",
                n.as_bytes(),
                b": unexpected indentation (descriptions use 2 spaces)",
            ])
        }
        K::ExpectedLine { line } => {
            let n = line.to_string();
            q_join(&[
                b"line ",
                n.as_bytes(),
                b": expected <key>: <required|optional> <type> ...",
            ])
        }
        K::NamespaceLine { line } => {
            let n = line.to_string();
            q_join(&[
                b"line ",
                n.as_bytes(),
                b": 'namespace:' is not allowed in a config schema",
            ])
        }
        K::InvalidKey { line, key: name } => {
            let n = line.to_string();
            q_join(&[
                b"line ",
                n.as_bytes(),
                b": invalid key '",
                name,
                b"' (expected ^[a-z][a-z0-9_-]*$)",
            ])
        }
        K::DuplicateKey { line, key: name } => {
            let n = line.to_string();
            q_join(&[
                b"line ",
                n.as_bytes(),
                b": key '",
                name,
                b"' declared twice",
            ])
        }
        K::ExpectedSpace { key: name } => {
            let mut out = key(name);
            out.extend_from_slice(b"expected space after ':'");
            out
        }
        K::Presence { key: name, word } => {
            let mut out = key(name);
            out.extend_from_slice(&q_join(&[
                b"presence must be required or optional, not '",
                word,
                b"'",
            ]));
            out
        }
        K::Type { key: name, word } => {
            let mut out = key(name);
            out.extend_from_slice(&q_join(&[
                b"type must be string, integer, boolean, or path, not '",
                word,
                b"'",
            ]));
            out
        }
        K::RequiredDefault { key: name } => {
            let mut out = key(name);
            out.extend_from_slice(b"required key cannot declare a default");
            out
        }
        K::DefaultMissing { key: name } => {
            let mut out = key(name);
            out.extend_from_slice(b"default clause requires a value");
            out
        }
        K::MalformedDefault { key: name } => {
            let mut out = key(name);
            out.extend_from_slice(b"malformed quoted default value");
            out
        }
        K::DefaultNotFinal { key: name } => {
            let mut out = key(name);
            out.extend_from_slice(b"default must be the final clause");
            out
        }
        K::OneOfTwice { key: name } => {
            let mut out = key(name);
            out.extend_from_slice(b"duplicate one-of clause");
            out
        }
        K::OneOfMissing { key: name } => {
            let mut out = key(name);
            out.extend_from_slice(b"one-of clause requires values");
            out
        }
        K::OneOfControl { key: name } => {
            let mut out = key(name);
            out.extend_from_slice(b"one-of set holds a control character");
            out
        }
        K::OneOfSetEmpty { key: name, set } => {
            let mut out = key(name);
            out.extend_from_slice(&q_join(&[b"one-of set '", set, b"' holds an empty value"]));
            out
        }
        K::ClauseAfterOneOf { key: name, clause } => {
            let mut out = key(name);
            out.extend_from_slice(&q_join(&[
                b"unexpected clause '",
                clause,
                b"' after one-of",
            ]));
            out
        }
        K::OneOfWhitespace { key: name, value } => {
            let mut out = key(name);
            out.extend_from_slice(&q_join(&[
                b"one-of value '",
                value,
                b"' cannot contain whitespace",
            ]));
            out
        }
        K::BoundTwice { key: name, min } => {
            let mut out = key(name);
            out.extend_from_slice(b"duplicate ");
            out.extend_from_slice(if *min { b"min" } else { b"max" });
            out.extend_from_slice(b" clause");
            out
        }
        K::BoundNotInteger {
            key: name,
            min,
            word,
        } => {
            let mut out = key(name);
            out.extend_from_slice(if *min { b"min" } else { b"max" });
            out.extend_from_slice(&q_join(&[b" takes an integer, not '", word, b"'"]));
            out
        }
        K::UnsupportedClause {
            key: name,
            clause,
            typ,
        } => {
            let mut out = key(name);
            out.extend_from_slice(&q_join(&[
                b"unsupported clause '",
                clause,
                b"' for type ",
                typ,
            ]));
            out
        }
        K::MinExceedsMax {
            key: name,
            min,
            max,
        } => {
            let mut out = key(name);
            out.extend_from_slice(&q_join(&[b"min (", min, b") exceeds max (", max, b")"]));
            out
        }
        K::InvalidDefault {
            key: name,
            value,
            fault,
        } => {
            let mut out = key(name);
            out.extend_from_slice(&q_join(&[
                b"invalid default '",
                value,
                b"': ",
                &value_body(fault),
            ]));
            out
        }
    }
}

/// A value's fault sentence, the schema grammar's own words.
fn value_body(fault: &ctx_core::config::schema::ValueFault) -> Vec<u8> {
    use ctx_core::config::schema::ValueFault as V;
    match fault {
        V::Newline => b"holds a newline or carriage return".to_vec(),
        V::NotUtf8 => b"is not valid UTF-8".to_vec(),
        V::Empty => b"cannot be empty".to_vec(),
        V::NotOneOf { value, set } => q_join(&[b"'", value, b"' is not one of ", set]),
        V::NotInteger { value } => q_join(&[b"takes an integer, not '", value, b"'"]),
        V::BelowMin { value, min } => q_join(&[value, b" is less than minimum ", min]),
        V::AboveMax { value, max } => q_join(&[value, b" exceeds maximum ", max]),
        V::NotBoolean { value } => q_join(&[b"takes true or false, not '", value, b"'"]),
        V::PathEmpty => b"path cannot be empty".to_vec(),
        V::PathControl => b"path holds a control character".to_vec(),
        V::UnknownType { typ } => q_join(&[b"unknown type ", typ]),
    }
}

/// The store grammar's sentence for one kind at one line: the declaration check's own line
/// numbers where today's sentence names them, and the values the kind carries. The one home of
/// these words; the storage data file reader's reworded program line is pinned to this function
/// by the test at the end of this module.
pub fn store_text_body(kind: &ctx_core::store_text::StoreTextKind, line: usize) -> Vec<u8> {
    use ctx_core::store_text::StoreTextKind as K;
    const GRAMMAR: &[u8] =
        b"a field line is <name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>]";
    let ln = line.to_string();
    let ln = ln.as_bytes();
    match kind {
        K::DeclarationCarriageReturn => q_join(&[b"declaration line ", ln, b" holds a carriage return"]),
        K::DeclarationNotUtf8 => q_join(&[b"declaration line ", ln, b" is not valid UTF-8"]),
        K::DeclarationEmpty => q_join(&[b"declaration line ", ln, b" is empty"]),
        K::DeclarationGrammar => q_join(&[b"declaration line ", ln, b": ", GRAMMAR]),
        K::FieldNameShape { field } => grammar_field(
            field,
            b"a field name is lowercase letters, digits, underscore, and dash, starting with a letter",
        ),
        K::FieldReserved { field } => grammar_field(field, &reserved_sentence()),
        K::FieldTwice { field } => grammar_field(field, b"declared twice"),
        K::FieldTrailingBlank { field } => grammar_field(field, b"the line ends with a blank"),
        K::FieldDoubledBlank { field } => grammar_field(field, b"the line holds a doubled blank"),
        K::FieldGrammar { field } => grammar_field(field, GRAMMAR),
        K::FieldPresence { field, word } => grammar_field(
            field,
            &q_join(&[
                b"the presence clause is required or optional, not '",
                word,
                b"'",
            ]),
        ),
        K::FieldShape { field, word } => grammar_field(
            field,
            &q_join(&[b"the shape clause is line or block, not '", word, b"'"]),
        ),
        K::FieldOneOfEmpty { field } => grammar_field(field, b"the one-of clause names no value"),
        K::FieldOneOfValueEmpty { field, set } => grammar_field(
            field,
            &q_join(&[b"the one-of set '", set, b"' holds an empty value"]),
        ),
        K::FieldClauseAfterOneOf { field, word } => grammar_field(
            field,
            &q_join(&[
                b"a clause after one-of ('",
                word,
                b"'): only a default may follow the one-of set",
            ]),
        ),
        K::FieldDefaultEmpty { field } => grammar_field(field, b"the default clause takes a value"),
        K::FieldUnknownClause { field, rest } => grammar_field(
            field,
            &q_join(&[b"unknown clause '", rest, b"' (", GRAMMAR, b")"]),
        ),
        K::FieldBlockList { field } => grammar_field(
            field,
            b"a block field cannot be a list (no write form adds a block item)",
        ),
        K::FieldBlockOneOf { field } => grammar_field(field, b"a block field takes no one-of set"),
        K::FieldBlockDefault { field } => grammar_field(field, b"a block field takes no default"),
        K::FieldListDefault { field } => grammar_field(field, b"a list field takes no default"),
        K::FieldRequiredDefault { field } => grammar_field(
            field,
            b"a required field takes no default (a default fills an absent optional field)",
        ),
        K::FieldTodayOneOf { field } => {
            grammar_field(field, b"a today default cannot satisfy a one-of set")
        }
        K::FieldDefaultNotInSet {
            field,
            default,
            set,
        } => grammar_field(
            field,
            &q_join(&[b"the default '", default, b"' is not one of ", set]),
        ),
        K::ActionMalformed { line } => q_join(&[
            b"action line ",
            line.to_string().as_bytes(),
            b" is malformed",
        ]),
        K::FieldValueNotUtf8 { field } => grammar_field(field, b"the value is not valid UTF-8"),
        K::FieldLineNewline { field } => grammar_field(
            field,
            b"a line value holds a newline or a carriage return",
        ),
        K::FieldBlockNul { field } => grammar_field(field, b"the block body holds a NUL byte"),
        K::FieldBlockCarriage { field } => {
            grammar_field(field, b"the block body holds a carriage return")
        }
        K::FieldEmptyValue { field } => {
            grammar_field(field, b"an empty value (unset removes a field)")
        }
        K::FieldNotDeclared { field } => q_join(&[b"field '", field, b"' is not declared"]),
        K::FieldValueNotInSet { field, value, set } => grammar_field(
            field,
            &q_join(&[b"'", value, b"' is not one of ", set]),
        ),
        K::FieldLineExpectedBlock { field } => {
            q_join(&[b"field '", field, b"' is a line field, not a block"])
        }
        K::FieldBlockExpectedLine { field } => q_join(&[
            b"field '",
            field,
            b"' is a block field: its value comes as a block",
        ]),
        K::FieldListSetRefused { field } => {
            q_join(&[b"field '", field, b"' is a list: add or remove its items"])
        }
        K::FieldSingleAddRefused { field } => {
            q_join(&[b"field '", field, b"' is single: set its value"])
        }
        K::FieldAlreadyHolds { field, value } => {
            q_join(&[b"field '", field, b"' already holds '", value, b"'"])
        }
        K::FieldHoldsNoItem { field, value } => {
            q_join(&[b"field '", field, b"' holds no item '", value, b"'"])
        }
        K::FieldRequiredUnset { field } => q_join(&[
            b"field '",
            field,
            b"' is required: unset would leave it absent",
        ]),
        K::FieldRequiredRemove { field } => q_join(&[
            b"field '",
            field,
            b"' is required: remove would leave it absent",
        ]),
        K::FieldRequiredAbsent { field } => {
            q_join(&[b"field '", field, b"' is required and absent"])
        }
        K::RecordMalformed { line } => q_join(&[
            b"the record is malformed at line ",
            line.to_string().as_bytes(),
        ]),
        K::RecordFieldTwice { line, field } => q_join(&[
            b"the record is malformed at line ",
            line.to_string().as_bytes(),
            b": field '",
            field,
            b"' appears twice",
        ]),
        K::DeclarationRemove { value } => {
            q_join(&[b"remove takes never, not '", value, b"'"])
        }
        K::MoveGrammar { line } => q_join(&[
            b"declaration move line ",
            line.to_string().as_bytes(),
            b" is malformed (act from <statuses|none> to <statuses> [needs a, b])",
        ]),
        K::DeclarationMissing { field } => {
            q_join(&[b"declaration lacks field '", field, b"'"])
        }
        K::DeclarationUnknown { field } => {
            q_join(&[b"declaration holds unknown field '", field, b"'"])
        }
        K::DeclarationMinting { value } => {
            q_join(&[b"minting takes given or generated, not '", value, b"'"])
        }
        K::DeclarationModuleShape { module } => q_join(&[
            b"malformed module '",
            module,
            b"' (lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit)",
        ]),
        K::DeclarationShape { field } => {
            q_join(&[b"declaration field '", field, b"' takes one line"])
        }
        K::DeclarationPathShape { value } => q_join(&[
            b"malformed declaration path '",
            value,
            b"' (lowercase letters, digits, dot, underscore, and dash per segment, starting with a letter or digit)",
        ]),
        K::DeclarationMechanicalMissing { field } => {
            q_join(&[b"declaration lacks mechanical field '", field, b"'"])
        }
        K::DeclarationMechanicalValue { field, value } => q_join(&[
            b"declaration mechanical field '",
            field,
            b"' reads '",
            value,
            b"'",
        ]),
        K::DeclarationDuplicate {
            module,
            parent,
            name,
        } => q_join(&[
            b"container '",
            name,
            b"' of module '",
            module,
            b"' is declared twice under parent '",
            parent,
            b"'",
        ]),
        K::NeverFieldChanged { field, container } => q_join(&[
            b"field '",
            field,
            b"' never changes in container '",
            container,
            b"'",
        ]),
        K::MoveRefused { from, to, container } => q_join(&[
            b"status '",
            from,
            b"' changes to '",
            to,
            b"' only along a listed move; container '",
            container,
            b"' lists none",
        ]),
        K::MoveNeedsField { move_name, field } => {
            q_join(&[b"move '", move_name, b"' needs '", field, b"'"])
        }
        K::KindNeverRemoved { container } => {
            q_join(&[b"container '", container, b"' is never removed"])
        }
        K::ContainerNotDeclared { container } => {
            q_join(&[b"container '", container, b"' is not declared"])
        }
        K::FieldNotDeclaredInContainer { field, container } => q_join(&[
            b"field '",
            field,
            b"' is not declared in container '",
            container,
            b"'",
        ]),
    }
}

fn grammar_field(field: &[u8], message: &[u8]) -> Vec<u8> {
    q_join(&[b"field '", field, b"': ", message])
}

fn reserved_sentence() -> Vec<u8> {
    let mut parts: Vec<Vec<u8>> = ctx_core::store_text::RESERVED
        .iter()
        .map(|r| r.as_bytes().to_vec())
        .collect();
    for p in ctx_core::store_text::RESERVED_PREFIXES {
        let mut part = b"any name starting with ".to_vec();
        part.extend_from_slice(p.as_bytes());
        parts.push(part);
    }
    let mut s = b"the name is reserved (".to_vec();
    let mut first = true;
    for part in parts {
        if !first {
            s.extend_from_slice(b", ");
        }
        first = false;
        s.extend_from_slice(&part);
    }
    s.push(b')');
    s
}

/// The conformance check's line for one violation, the newline included: the words
/// store-fields.awk printed, made here from the field and its values.
pub fn store_violation_line(v: &ctx_core::store_text::StoreViolation) -> Vec<u8> {
    use ctx_core::store_text::StoreViolation as V;
    let mut out = match v {
        V::RequiredAbsent { field } => q_join(&[field, b": required and absent"]),
        V::LineForBlock { field } => {
            q_join(&[field, b": stored as a line where a block is declared"])
        }
        V::BlockForLine { field } => {
            q_join(&[field, b": stored as a block where a line is declared"])
        }
        V::Count { field, count } => q_join(&[
            field,
            b": holds ",
            count.to_string().as_bytes(),
            b" values where one is declared",
        ]),
        V::NotInSet { field, value, set } => {
            q_join(&[field, b": '", value, b"' is not one of ", set])
        }
        V::Leftover { field } => q_join(&[field, b": not declared (a leftover field)"]),
    };
    out.push(b'\n');
    out
}

/// A mode registry as today joined it, an empty registry as no text at all.
fn names_of(names: &[Bytes]) -> Bytes {
    let mut out = Vec::new();
    for (i, n) in names.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(n);
    }
    out
}

/// A name list as today joined it, `none` when it is empty.
fn list_of(names: &[Bytes]) -> Bytes {
    if names.is_empty() {
        return b"none".to_vec();
    }
    let mut out = Vec::new();
    for (i, n) in names.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(n);
    }
    out
}

/// The lifecycle move's sentence: `<subject> '<id>' is <status>; <verb> moves only from
/// <allowed, joined by ' or '>`.
fn transition(subject: &[u8], id: &[u8], status: &[u8], allowed: &[Bytes], verb: &[u8]) -> Vec<u8> {
    let mut words = Vec::new();
    for (i, a) in allowed.iter().enumerate() {
        if i > 0 {
            words.extend_from_slice(b" or ");
        }
        words.extend_from_slice(a);
    }
    q_join(&[
        subject,
        b" '",
        id,
        b"' is ",
        status,
        b"; ",
        verb,
        b" moves only from ",
        &words,
    ])
}

/// The words a selector's shape refusal names, today's bytes.
fn selector_word(word: SelectorWord) -> &'static [u8] {
    match word {
        SelectorWord::TaskSlug => b"task slug",
        SelectorWord::FindingName => b"finding NAME",
        SelectorWord::EntrySlug => b"entry slug",
        SelectorWord::Group => b"group",
    }
}

/// The words a field check names, today's bytes.
fn field_name(field: Field) -> &'static [u8] {
    match field {
        Field::Objective => b"objective",
        Field::Attention => b"attention",
        Field::Evidence => b"evidence",
        Field::Reason => b"reason",
        Field::Desc => b"desc",
        Field::Criteria => b"criteria",
        Field::Details => b"details",
        Field::ReposElement => b"repos element",
        Field::RefsElement => b"refs element",
        Field::Slug => b"slug",
        Field::What => b"what",
        Field::Group => b"group",
        Field::Thread => b"thread",
        Field::Rhythm => b"rhythm",
        Field::Summary => b"summary",
        Field::Supersedes => b"supersedes",
        Field::SupersedesReason => b"supersedes_reason",
    }
}

/// The exit class today's line ends with: the storage call's own code for a failed read, the
/// driver's trailing code (else the storage write class) for a landing, and the code's class for
/// every other kind.
pub fn exit_class(r: &Refusal) -> i32 {
    // the data program's own mode refusal kept today's exit 1 under the capability code, where
    // every other capability refusal exits 2; kept as today's bytes
    if matches!(r.kind, RefusalKind::SearchModeUnsupported { .. }) {
        return 1;
    }
    match &r.kind {
        RefusalKind::ReadFailed { code, .. } => *code,
        RefusalKind::SweepFailed { code, .. } => *code,
        RefusalKind::LandingFailed { line } => {
            let body = landing_body(r.function, line);
            trailing_code(&body).map_or_else(|| class(r.code.as_bytes()), class)
        }
        _ => class(r.code.as_bytes()),
    }
}

/// The storage, driver, and capability failures are 2, the rest 1.
fn class(code: &[u8]) -> i32 {
    if code.starts_with(b"ERR_STORAGE_")
        || code.starts_with(b"ERR_DRIVER_")
        || code.starts_with(b"ERR_CAPABILITY_")
    {
        2
    } else {
        1
    }
}

/// Today's store_fail body: the store call's own message, the driver resolver's line, or the
/// fixed fallback for the call. An upkeep's failure is today's store check frame: the call's
/// first line past its first `: error: `, or that line whole.
/// The word a landing's storage line carries: the conditional write's own call, or the module's one
/// batch every other landing makes.
fn landing_body(function: Function, stderr: &[u8]) -> Vec<u8> {
    match function {
        Function::StoreCond | Function::RecordPut | Function::RecordSet => {
            storage_body(ReadCall::Cond, stderr)
        }
        _ => storage_body(ReadCall::Batch, stderr),
    }
}

fn storage_body(call: ReadCall, stderr: &[u8]) -> Vec<u8> {
    let (word, fallback): (&[u8], &[u8]) = match call {
        // the store read verbs re-framed the storage's own line as today's helper did: the first
        // line, past its first `: error: ` when it holds one, whole otherwise, no family fallback
        ReadCall::StoreGet | ReadCall::StoreList | ReadCall::StoreSearch => {
            let first = stderr.split(|&c| c == b'\n').next().unwrap_or_default();
            return match first.windows(9).position(|w| w == b": error: ") {
                Some(p) => first[p + 9..].to_vec(),
                None => first.to_vec(),
            };
        }
        ReadCall::Health | ReadCall::Leftovers | ReadCall::Sweep | ReadCall::Place => {
            let first = stderr.split(|&c| c == b'\n').next().unwrap_or_default();
            return match first.windows(9).position(|w| w == b": error: ") {
                Some(p) => first[p + 9..].to_vec(),
                None => first.to_vec(),
            };
        }
        ReadCall::Get => (
            b"store.get",
            b"the storage layer read failed (ERR_STORAGE_READ)",
        ),
        ReadCall::List => (
            b"store.list",
            b"the storage layer list failed (ERR_STORAGE_READ)",
        ),
        ReadCall::Scan => (
            b"store.scan",
            b"the storage layer read failed (ERR_STORAGE_READ)",
        ),
        ReadCall::Search => (
            b"store.search",
            b"the storage layer read failed (ERR_STORAGE_READ)",
        ),
        ReadCall::Batch => (
            b"store.batch",
            b"the storage layer batch failed (ERR_STORAGE_WRITE)",
        ),
        ReadCall::Cond => (
            b"store.cond",
            b"the storage layer write failed (ERR_STORAGE_WRITE)",
        ),
    };
    let prefix = q_join(&[word, b": error: "]);
    let mut msg: Vec<u8> = Vec::new();
    for l in stderr.split(|&c| c == b'\n') {
        if let Some(m) = l.strip_prefix(prefix.as_slice()) {
            msg = m.to_vec();
            break;
        }
    }
    if msg.is_empty() {
        if let Some(first) = stderr.split(|&c| c == b'\n').next() {
            if first.starts_with(b"driver-resolver: ") {
                msg = first.to_vec();
            }
        }
    }
    if msg.is_empty() {
        msg = fallback.to_vec();
    }
    msg
}

/// The words a sweep segment's refusal names it by: a unit, a key segment outside the units, or
/// the loose top of both roots.
fn sweep_what(segment: &SweepSegment) -> Vec<u8> {
    match segment {
        SweepSegment::Unit(name) => q_join(&[b"unit '", name, b"'"]),
        SweepSegment::Prefix(name) => q_join(&[b"key segment '", name, b"' outside the units"]),
        SweepSegment::Top => b"the top of the roots".to_vec(),
    }
}

/// The segment's own name, the one the joined refusal does not quote.
fn sweep_name(segment: &SweepSegment) -> &[u8] {
    match segment {
        SweepSegment::Unit(name) | SweepSegment::Prefix(name) => name,
        SweepSegment::Top => b"",
    }
}

/// The `(ERR_...)` code a driver's message ends with.
fn trailing_code(msg: &[u8]) -> Option<&[u8]> {
    let body = msg.strip_suffix(b")")?;
    let open = body.iter().rposition(|&c| c == b'(')?;
    if open > 0 && body[open - 1] == b' ' && body[open + 1..].starts_with(b"ERR_") {
        Some(&body[open + 1..])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{exit_class, Form};
    use ctx_core::contract::{
        Field, Function, ReadCall, Refusal, RefusalKind, SelectorWord, StoreOwnedWrite,
        SweepSegment, ERR_CAPABILITY_UNSUPPORTED, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND,
        ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION, ERR_STORAGE_CORRUPT, ERR_STORAGE_READ,
        ERR_STORAGE_WRITE, ERR_UNIT_CLOSED,
    };
    use ctx_core::store_text::ERR_SCHEMA_VIOLATION;

    fn r(function: Function, code: ctx_core::contract::Code, kind: RefusalKind) -> Refusal {
        Refusal::new(function, code, kind)
    }

    fn line_of(r: &Refusal) -> String {
        String::from_utf8(super::line(r, Form::Line)).expect("the line's bytes")
    }

    fn door_of(r: &Refusal) -> String {
        String::from_utf8(super::line(r, Form::Door)).expect("the door's bytes")
    }

    #[test]
    fn the_record_write_wire_problems_render_the_pinned_door_lines() {
        use ctx_core::contract::RecordWireProblem as P;
        let f = |s: &str| s.as_bytes().to_vec();
        let cases: Vec<(usize, P, &str)> = vec![
            (0, P::EmptyRequest, "a request carries at least one item"),
            (
                1,
                P::UnknownItem { word: f("patch") },
                "item 1: unknown item 'patch' (record or remove)",
            ),
            (
                2,
                P::RecordMissingPiece,
                "item 2: a record names its container, address, and fields",
            ),
            (
                1,
                P::MalformedField { line: 2 },
                "item 1: malformed record line 2",
            ),
            (
                1,
                P::DuplicateHeader {
                    raw: f("if-version="),
                },
                "item 1: duplicate line 'if-version='",
            ),
            (
                1,
                P::StrayHeader {
                    raw: f("container="),
                },
                "item 1: stray line 'container='",
            ),
            (
                1,
                P::MalformedCondition { value: f("two") },
                "item 1: malformed if-version 'two' (name a version or absent)",
            ),
            (
                1,
                P::RemovalNoReason,
                "item 1: a removal carries its reason",
            ),
            (
                2,
                P::RepeatedAddress {
                    address: f("memo/m1"),
                    first_item: 1,
                },
                "item 2: address 'memo/m1' repeats item 1",
            ),
        ];
        for (item, problem, want) in cases {
            let x = r(
                Function::RecordWrite,
                ERR_INVALID_ARGUMENT,
                RefusalKind::RecordWire { item, problem },
            );
            assert_eq!(
                door_of(&x),
                format!("record.write: error: {want} (ERR_INVALID_ARGUMENT)\n")
            );
            assert_eq!(
                line_of(&x),
                format!("record.write: error: {want} (ERR_INVALID_ARGUMENT)\n")
            );
        }
    }

    #[test]
    fn the_reference_checks_kinds_read_the_apps_own_lines() {
        let label = b"task add".to_vec();
        let compressed = r(
            Function::RefCheck,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefCompressed {
                label: label.clone(),
                value: b"~/entry/x".to_vec(),
                unit: b"u".to_vec(),
                rest: b"entry/x".to_vec(),
            },
        );
        assert_eq!(
            line_of(&compressed),
            "task add: error: malformed ref '~/entry/x': a compressed view form; a reference is a full address <owner>#<path>; write unit#u/entry/x (ERR_INVALID_ARGUMENT)\n"
        );
        let suggested = r(
            Function::RefCheck,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefSuggested {
                label: label.clone(),
                value: b"task#t".to_vec(),
                full: b"unit#u/task/t".to_vec(),
            },
        );
        assert_eq!(
            line_of(&suggested),
            "task add: error: malformed ref 'task#t': a reference is a full address <owner>#<path>; write unit#u/task/t (ERR_INVALID_ARGUMENT)\n"
        );
        let shape = r(
            Function::RefCheck,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefCheckShape {
                label: label.clone(),
                value: b"a b".to_vec(),
            },
        );
        assert_eq!(
            line_of(&shape),
            "task add: error: malformed ref 'a b': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)\n"
        );
        let missing = r(
            Function::RefCheck,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefCheckMissing {
                label: label.clone(),
                reference: b"unit#u/task/t".to_vec(),
            },
        );
        assert_eq!(
            line_of(&missing),
            "task add: error: ref 'unit#u/task/t': target not found (ERR_ENTITY_NOT_FOUND)\n"
        );
        let uninstalled = r(
            Function::RefCheck,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefCheckOwnerNotInstalled {
                label: label.clone(),
                reference: b"memos#x".to_vec(),
                owner: b"memos".to_vec(),
            },
        );
        assert_eq!(
            line_of(&uninstalled),
            "task add: error: ref 'memos#x': owner 'memos' is not installed (ERR_ENTITY_NOT_FOUND)\n"
        );
        let noget = r(
            Function::RefCheck,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefCheckOwnerNoGetVerb {
                label,
                reference: b"rhythm#x".to_vec(),
                owner: b"rhythm".to_vec(),
            },
        );
        assert_eq!(
            line_of(&noget),
            "task add: error: ref 'rhythm#x': owner 'rhythm' has no get verb (ERR_ENTITY_NOT_FOUND)\n"
        );
    }

    #[test]
    fn malformed_unit_reads_todays_sentence() {
        let x = r(
            Function::TaskAdd,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedUnit {
                unit: b"bad unit".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: malformed unit 'bad unit' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn missing_unit_reads_todays_sentence() {
        let x = r(
            Function::SessionCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        );
        assert_eq!(
            line_of(&x),
            "session.create: error: missing the unit (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn missing_task_slug_reads_todays_sentence() {
        let x = r(
            Function::TaskDrop,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingTaskSlug,
        );
        assert_eq!(
            line_of(&x),
            "task.drop: error: missing the task slug (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn missing_repo_reads_todays_sentence() {
        let x = r(
            Function::SessionUnits,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingRepo,
        );
        assert_eq!(
            line_of(&x),
            "session.units: error: missing the repo (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn malformed_repo_reads_todays_sentence() {
        let x = r(
            Function::SessionUnits,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedRepo {
                repo: b"/repo".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "session.units: error: malformed repo '/repo' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn missing_lane_reads_todays_sentence() {
        let x = r(
            Function::LaneGet,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingLane,
        );
        assert_eq!(
            door_of(&x),
            "lane.get: error: missing the lane (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn malformed_lane_reads_todays_sentence() {
        let x = r(
            Function::LaneGet,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedLane {
                lane: b"bad lane".to_vec(),
            },
        );
        assert_eq!(
            door_of(&x),
            "lane.get: error: malformed lane 'bad lane' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_get_takes_reads_todays_sentence() {
        let x = r(
            Function::LaneGet,
            ERR_INVALID_ARGUMENT,
            RefusalKind::LaneGetTakes {
                artifact: b"notes".to_vec(),
            },
        );
        assert_eq!(
            door_of(&x),
            "lane.get: error: lane.get takes recipe, journal, or report: 'notes' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_not_found_reads_todays_sentence() {
        let x = r(
            Function::LaneGet,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::LaneNotFound {
                lane: b"l".to_vec(),
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            door_of(&x),
            "lane.get: error: lane 'l' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_exists_reads_todays_sentence() {
        let x = r(
            Function::LaneCreate,
            ERR_ENTITY_EXISTS,
            RefusalKind::LaneExists {
                lane: b"l".to_vec(),
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "lane.create: error: lane 'l' already exists in unit 'u' (ERR_ENTITY_EXISTS)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_started_reads_todays_sentence() {
        let x = r(
            Function::LaneCreate,
            ERR_INVALID_TRANSITION,
            RefusalKind::LaneStarted {
                lane: b"l".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "lane.create: error: lane 'l' is started; lane.create replace moves only from an unstarted lane; a started lane takes a new lane (ERR_INVALID_TRANSITION)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_create_mode_reads_todays_sentence() {
        let x = r(
            Function::LaneCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::LaneCreateMode {
                argument: b"bogus".to_vec(),
            },
        );
        assert_eq!(
            door_of(&x),
            "lane.create: error: lane.create takes the mode replace: 'bogus' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_entry_exists_reads_todays_sentence() {
        let x = r(
            Function::LaneRecord,
            ERR_ENTITY_EXISTS,
            RefusalKind::LaneEntryExists {
                lane: b"l".to_vec(),
                slug: b"s".to_vec(),
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "lane.record: error: lane entry 'l/s' already exists in unit 'u' (ERR_ENTITY_EXISTS)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn malformed_lane_slug_reads_todays_sentence() {
        let x = r(
            Function::LaneRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedLaneSlug {
                slug: b"bad slug".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "lane.record: error: malformed slug 'bad slug' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_report_sections_read_the_both_lists_form() {
        let x = r(
            Function::LaneWriteReport,
            ERR_INVALID_ARGUMENT,
            RefusalKind::LaneReportSections {
                lane: b"replay-x".to_vec(),
                missing: vec![b"OVERVIEW".to_vec(), b"LIMITS".to_vec()],
                empty: vec![b"PILE".to_vec()],
            },
        );
        assert_eq!(
            line_of(&x),
            "lane report: error: the report of lane replay-x lacks the sections OVERVIEW, LIMITS and leaves PILE empty, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
        // the data door keeps the function's contract name for the same kind
        assert_eq!(
            door_of(&x),
            "lane.write_report: error: the report of lane replay-x lacks the sections OVERVIEW, LIMITS and leaves PILE empty, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn lane_report_sections_read_the_missing_only_form() {
        let x = r(
            Function::LaneWriteReport,
            ERR_INVALID_ARGUMENT,
            RefusalKind::LaneReportSections {
                lane: b"replay-x".to_vec(),
                missing: vec![b"OVERVIEW".to_vec(), b"LIMITS".to_vec()],
                empty: Vec::new(),
            },
        );
        assert_eq!(
            line_of(&x),
            "lane report: error: the report of lane replay-x lacks the sections OVERVIEW, LIMITS, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_report_sections_read_the_empty_only_form() {
        let x = r(
            Function::LaneWriteReport,
            ERR_INVALID_ARGUMENT,
            RefusalKind::LaneReportSections {
                lane: b"replay-x".to_vec(),
                missing: Vec::new(),
                empty: vec![b"PILE".to_vec()],
            },
        );
        assert_eq!(
            line_of(&x),
            "lane report: error: the report of lane replay-x leaves the sections PILE empty, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn lane_report_empty_reads_its_sentence_and_the_lane_report_label() {
        let x = r(
            Function::LaneWriteReport,
            ERR_INVALID_ARGUMENT,
            RefusalKind::LaneReportEmpty {
                lane: b"replay-x".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "lane report: error: the report of lane replay-x is empty; a report is never empty, and it carries the sections its recipe names (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(
            door_of(&x),
            "lane.write_report: error: the report of lane replay-x is empty; a report is never empty, and it carries the sections its recipe names (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn every_other_lane_write_report_refusal_keeps_its_contract_label() {
        let x = r(
            Function::LaneWriteReport,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::LaneNotFound {
                lane: b"l".to_vec(),
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "lane.write_report: error: lane 'l' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(
            door_of(&x),
            "lane.write_report: error: lane 'l' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n"
        );
    }

    #[test]
    fn the_lane_verbs_open_an_address_refusal_with_their_words() {
        let missing = |function| {
            r(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::RefTargetMissing {
                    reference: b"unit#u/task/t".to_vec(),
                },
            )
        };
        assert_eq!(
            line_of(&missing(Function::LaneCreate)),
            "lane create: error: ref 'unit#u/task/t': target not found (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(
            line_of(&missing(Function::LaneRecord)),
            "lane record: error: ref 'unit#u/task/t': target not found (ERR_ENTITY_NOT_FOUND)\n"
        );
    }

    #[test]
    fn unit_not_found_reads_todays_sentence() {
        let x = r(
            Function::TaskList,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::UnitNotFound {
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.list: error: unit 'u' not found (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn journal_missing_reads_todays_sentence() {
        let x = r(
            Function::SessionBoard,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::JournalMissing {
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "session.board: error: artifact 'journal' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(exit_class(&x), 1);
        // the data door's form opens with the function name alone
        let y = r(
            Function::SessionAudit,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::JournalMissing {
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            door_of(&y),
            "session.audit: error: artifact 'journal' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n"
        );
    }

    #[test]
    fn unit_closed_reads_todays_sentence() {
        let x = r(
            Function::TaskAdd,
            ERR_UNIT_CLOSED,
            RefusalKind::UnitClosed {
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: unit 'u' is CLOSED; a closed unit takes no writes (ERR_UNIT_CLOSED)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn missing_payload_key_reads_todays_sentence() {
        let x = r(
            Function::TaskComplete,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingPayloadKey {
                key: b"evidence".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.complete: error: missing payload key evidence (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn takes_one_line_reads_todays_sentence() {
        let x = r(
            Function::TaskAdd,
            ERR_INVALID_ARGUMENT,
            RefusalKind::TakesOneLine {
                field: Field::Objective,
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: objective takes one line (ERR_INVALID_ARGUMENT)\n"
        );
        // the entry's slug joins the single-word fields
        let x = r(
            Function::EntryRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::TakesOneLine { field: Field::Slug },
        );
        assert_eq!(
            line_of(&x),
            "entry.record: error: slug takes one line (ERR_INVALID_ARGUMENT)\n"
        );
        // the two two-word fields keep today's words through the renderer's map
        for (field, word) in [
            (Field::RefsElement, "refs element"),
            (Field::ReposElement, "repos element"),
        ] {
            let x = r(
                Function::TaskAdd,
                ERR_INVALID_ARGUMENT,
                RefusalKind::TakesOneLine { field },
            );
            assert_eq!(
                line_of(&x),
                format!("task.add: error: {word} takes one line (ERR_INVALID_ARGUMENT)\n")
            );
        }
    }

    #[test]
    fn holds_carriage_return_reads_todays_sentence() {
        let x = r(
            Function::SessionCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::HoldsCarriageReturn {
                field: Field::Attention,
            },
        );
        assert_eq!(
            line_of(&x),
            "session.create: error: attention holds a carriage return (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn ref_short_form_reads_todays_sentence() {
        let x = r(
            Function::TaskAdd,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefShortForm {
                reference: b"journal#x".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: malformed ref 'journal#x': a reference is a full address <owner>#<path> (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn ref_broken_shape_escapes_and_reads_todays_sentence() {
        let x = r(
            Function::TaskUpdate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RefBrokenShape {
                reference: b"a\tb".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.update: error: malformed ref 'a\\tb': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn malformed_list_count_reads_todays_sentence() {
        let x = r(
            Function::TaskAdd,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedListCount {
                key: b"refs".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: malformed list count refs.count (ERR_INVALID_ARGUMENT)\n"
        );
        // the entry's closers count keeps today's shorter line
        let x = r(
            Function::EntryRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedClosersCount,
        );
        assert_eq!(
            line_of(&x),
            "entry.record: error: malformed closers.count (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn list_lacks_element_reads_todays_sentence() {
        let x = r(
            Function::TaskAdd,
            ERR_INVALID_ARGUMENT,
            RefusalKind::ListLacksElement {
                key: b"refs".to_vec(),
                element: 2,
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: the list refs lacks element 2 (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn ref_target_missing_reads_todays_verb_label() {
        let x = r(
            Function::TaskAdd,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefTargetMissing {
                reference: b"file#nope".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task add: error: ref 'file#nope': target not found (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(
            door_of(&x),
            "task.add: error: ref 'file#nope': target not found (ERR_ENTITY_NOT_FOUND)\n"
        );
    }

    #[test]
    fn ref_owner_not_installed_reads_todays_verb_label() {
        let x = r(
            Function::TaskUpdate,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefOwnerNotInstalled {
                reference: b"memos#x/y".to_vec(),
                owner: b"memos".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task update: error: ref 'memos#x/y': owner 'memos' is not installed (ERR_ENTITY_NOT_FOUND)\n"
        );
    }

    #[test]
    fn ref_owner_no_get_verb_reads_todays_verb_label() {
        let x = r(
            Function::TaskAdd,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RefOwnerNoGetVerb {
                reference: b"rhythm#x".to_vec(),
                owner: b"rhythm".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task add: error: ref 'rhythm#x': owner 'rhythm' has no get verb (ERR_ENTITY_NOT_FOUND)\n"
        );
    }

    #[test]
    fn anchor_malformed_reads_todays_sentence() {
        let x = r(
            Function::TaskComplete,
            ERR_STORAGE_CORRUPT,
            RefusalKind::AnchorMalformed {
                anchor: b"A0".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.complete: error: the state's current_anchor 'A0' is not A<N> (ERR_STORAGE_CORRUPT)\n"
        );
        assert_eq!(exit_class(&x), 2);
    }

    #[test]
    fn task_exists_reads_todays_sentence() {
        let x = r(
            Function::TaskAdd,
            ERR_ENTITY_EXISTS,
            RefusalKind::TaskExists {
                slug: b"t1".to_vec(),
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: task 't1' already exists in unit 'u' (ERR_ENTITY_EXISTS)\n"
        );
    }

    #[test]
    fn task_not_found_reads_todays_sentence() {
        let x = r(
            Function::TaskGet,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::TaskNotFound {
                slug: b"t9".to_vec(),
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.get: error: task 't9' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n"
        );
    }

    #[test]
    fn transition_reads_todays_sentence() {
        let x = r(
            Function::TaskStart,
            ERR_INVALID_TRANSITION,
            RefusalKind::Transition {
                slug: b"t2".to_vec(),
                status: b"IN_PROGRESS".to_vec(),
                allowed: vec![b"TODO".to_vec()],
                verb: b"task.start".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.start: error: task 't2' is IN_PROGRESS; task.start moves only from TODO (ERR_INVALID_TRANSITION)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn unit_transition_reads_todays_sentence() {
        let x = r(
            Function::SessionClose,
            ERR_INVALID_TRANSITION,
            RefusalKind::UnitTransition {
                unit: b"u".to_vec(),
                status: b"CLOSED".to_vec(),
                allowed: b"ACTIVE".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "session.close: error: unit 'u' is CLOSED; session.close moves only from ACTIVE (ERR_INVALID_TRANSITION)\n"
        );
        assert_eq!(exit_class(&x), 1);
        let y = r(
            Function::SessionReopen,
            ERR_INVALID_TRANSITION,
            RefusalKind::UnitTransition {
                unit: b"u".to_vec(),
                status: b"ACTIVE".to_vec(),
                allowed: b"CLOSED".to_vec(),
            },
        );
        assert_eq!(
            door_of(&y),
            "session.reopen: error: unit 'u' is ACTIVE; session.reopen moves only from CLOSED (ERR_INVALID_TRANSITION)\n"
        );
    }

    #[test]
    fn date_malformed_reads_todays_sentence() {
        let x = r(
            Function::TaskComplete,
            ERR_INVALID_ARGUMENT,
            RefusalKind::DateMalformed,
        );
        assert_eq!(
            line_of(&x),
            "task.complete: error: date takes YYYY-MM-DD (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn objective_unchanged_reads_todays_sentence() {
        let x = r(
            Function::SessionObjective,
            ERR_INVALID_ARGUMENT,
            RefusalKind::ObjectiveUnchanged,
        );
        assert_eq!(
            line_of(&x),
            "session.objective: error: the objective is unchanged (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn drop_in_progress_reads_todays_sentence() {
        let x = r(
            Function::TaskDrop,
            ERR_INVALID_TRANSITION,
            RefusalKind::DropInProgress {
                slug: b"t2".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.drop: error: task 't2' is IN_PROGRESS; task.drop moves only from TODO or DONE; reopen an IN_PROGRESS task before dropping it (ERR_INVALID_TRANSITION)\n"
        );
    }

    #[test]
    fn list_status_reads_todays_sentence() {
        let x = r(
            Function::TaskList,
            ERR_INVALID_ARGUMENT,
            RefusalKind::ListStatus {
                status: b"in_progress".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.list: error: task.list takes TODO, IN_PROGRESS, DONE, or all: 'in_progress' (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn malformed_slug_reads_todays_sentence() {
        let x = r(
            Function::TaskGet,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedSlug {
                slug: b"bad slug".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.get: error: malformed task slug 'bad slug' (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn unit_exists_reads_todays_sentence() {
        let x = r(
            Function::SessionCreate,
            ERR_ENTITY_EXISTS,
            RefusalKind::UnitExists {
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "session.create: error: unit 'u' already exists (ERR_ENTITY_EXISTS)\n"
        );
    }

    #[test]
    fn malformed_repos_count_reads_todays_sentence() {
        let x = r(
            Function::SessionCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedReposCount,
        );
        assert_eq!(
            line_of(&x),
            "session.create: error: malformed list count repos.count (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn repos_lacks_element_reads_todays_sentence() {
        let x = r(
            Function::SessionCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::ReposLacksElement { element: 2 },
        );
        assert_eq!(
            line_of(&x),
            "session.create: error: the list repos lacks element 2 (ERR_INVALID_ARGUMENT)\n"
        );
    }

    #[test]
    fn unexpected_argument_reads_todays_door_sentence() {
        let x = r(
            Function::TaskGet,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: b"junk".to_vec(),
            },
        );
        assert_eq!(
            door_of(&x),
            "task.get: error: unexpected argument 'junk' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(
            line_of(&x),
            "task.get: error: unexpected argument 'junk' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
    }

    #[test]
    fn the_entry_read_kinds_read_todays_lines() {
        let cases = [
            (
                Function::EntryGet,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MissingEntrySlug,
                "entry.get: error: missing the entry slug (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                Function::EntryGet,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::EntryNotFound {
                    slug: b"2026-01-01-x".to_vec(),
                    unit: b"u".to_vec(),
                },
                "entry.get: error: entry '2026-01-01-x' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n",
            ),
            (
                Function::EntryList,
                ERR_INVALID_ARGUMENT,
                RefusalKind::UnknownOption {
                    argument: b"--anchor=x".to_vec(),
                },
                "entry.list: error: unknown option '--anchor=x' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                Function::EntryList,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MalformedGroup {
                    argument: b"--group=bad group".to_vec(),
                },
                "entry.list: error: malformed group in '--group=bad group' (ERR_INVALID_ARGUMENT)\n",
            ),
        ];
        for (function, code, kind, want) in cases {
            let x = r(function, code, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(door_of(&x), want);
            assert_eq!(exit_class(&x), 1);
        }
    }

    #[test]
    fn the_unit_searches_kinds_read_todays_lines_and_the_mode_keeps_exit_one() {
        let cases = [
            (
                ERR_INVALID_ARGUMENT,
                RefusalKind::SearchLimit {
                    value: b"x".to_vec(),
                },
                "search.query: error: --limit takes a number, 0 for every result: 'x' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                ERR_INVALID_ARGUMENT,
                RefusalKind::SearchEntity {
                    value: b"bogus".to_vec(),
                },
                "search.query: error: unknown entity type 'bogus' (session, task, entry, finding, lane, lane_entry, all) (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                ERR_INVALID_ARGUMENT,
                RefusalKind::SearchModeMalformed {
                    value: b"Fuzzy".to_vec(),
                },
                "search.query: error: malformed mode 'Fuzzy' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                ERR_INVALID_ARGUMENT,
                RefusalKind::SearchQueryEmpty,
                "search.query: error: the search query is empty (ERR_INVALID_ARGUMENT)\n",
            ),
        ];
        for (code, kind, want) in cases {
            let x = r(Function::SearchQuery, code, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(door_of(&x), want);
            assert_eq!(exit_class(&x), 1);
        }
        let mode = r(
            Function::SearchQuery,
            ERR_CAPABILITY_UNSUPPORTED,
            RefusalKind::SearchModeUnsupported {
                mode: b"Fuzzy".to_vec(),
            },
        );
        assert_eq!(
            line_of(&mode),
            "search.query: error: mode 'Fuzzy' is not supported; answerable modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n"
        );
        assert_eq!(door_of(&mode), line_of(&mode));
        assert_eq!(exit_class(&mode), 1);
    }

    #[test]
    fn read_failed_takes_the_calls_message_under_the_function() {
        let x = r(
            Function::TaskAdd,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::Get,
                code: 2,
                line: b"store.get: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n"
        );
        assert_eq!(exit_class(&x), 2);
    }

    #[test]
    fn a_storage_place_read_failed_renders_the_resolver_line_under_its_label() {
        let gate = r(
            Function::StoragePlace,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::Place,
                code: 1,
                line: b"storage.place: error: namespace 'nosuch' is declared by no module data file (ERR_ENTITY_NOT_FOUND)\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&gate),
            "storage.place: error: namespace 'nosuch' is declared by no module data file (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(door_of(&gate), line_of(&gate));
        assert_eq!(exit_class(&gate), 1);
        let driver = r(
            Function::StoragePlace,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::Place,
                code: 2,
                line: b"driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&driver),
            "storage.place: error: driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n"
        );
        assert_eq!(exit_class(&driver), 2);
    }

    #[test]
    fn read_failed_takes_the_driver_line_then_the_calls_fallback() {
        let driver = r(
            Function::TaskGet,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::Get,
                code: 127,
                line: b"driver-resolver: the driver is gone\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&driver),
            "task.get: error: driver-resolver: the driver is gone\n"
        );
        assert_eq!(exit_class(&driver), 127);
        let fallback = r(
            Function::SessionCreate,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::List,
                code: 126,
                line: b"anything else\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&fallback),
            "session.create: error: the storage layer list failed (ERR_STORAGE_READ)\n"
        );
        assert_eq!(exit_class(&fallback), 126);
    }

    #[test]
    fn a_store_checks_failed_upkeep_is_todays_store_check_frame() {
        let sweep = r(
            Function::StoreCheck,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::Sweep,
                code: 2,
                line: b"storage.sweep: error: 1 entry whose name holds a newline lies in the reach (ERR_STORAGE_READ)\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&sweep),
            "store check: error: 1 entry whose name holds a newline lies in the reach (ERR_STORAGE_READ)\n"
        );
        assert_eq!(exit_class(&sweep), 2);
        let leftovers = r(
            Function::StoreCheck,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::Leftovers,
                code: 126,
                line: b"/usr/bin/sh: cannot run\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&leftovers),
            "store check: error: /usr/bin/sh: cannot run\n"
        );
        assert_eq!(exit_class(&leftovers), 126);
        let health = r(
            Function::StoreCheck,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::Health,
                code: 1,
                line: b"storage.health: error: the driver is gone (ERR_STORAGE_READ)\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&health),
            "store check: error: the driver is gone (ERR_STORAGE_READ)\n"
        );
        assert_eq!(exit_class(&health), 1);
    }

    #[test]
    fn a_sweeps_lines_are_todays() {
        let shadow = r(
            Function::UnitSweep,
            ERR_ENTITY_EXISTS,
            RefusalKind::SweepShadowed {
                segment: SweepSegment::Unit(b"g-b".to_vec()),
                namespace: b"unit".to_vec(),
                count: 3,
            },
        );
        assert_eq!(
            line_of(&shadow),
            "unit.sweep: error: unit 'g-b': key prefix 'g-b/' is held in both roots of namespace 'unit', so the sweep would take the deprecated root's copy of 3 keys the root holds too; it swept nothing of it (ctx unit migrate refuses it too) (ERR_ENTITY_EXISTS)\n"
        );
        assert_eq!(exit_class(&shadow), 1);
        let one = r(
            Function::UnitSweep,
            ERR_ENTITY_EXISTS,
            RefusalKind::SweepShadowed {
                segment: SweepSegment::Prefix(b"nounit".to_vec()),
                namespace: b"unit".to_vec(),
                count: 1,
            },
        );
        assert_eq!(
            line_of(&one),
            "unit.sweep: error: key segment 'nounit' outside the units: key prefix 'nounit/' is held in both roots of namespace 'unit', so the sweep would take the deprecated root's copy of 1 key the root holds too; it swept nothing of it (ctx unit migrate refuses it too) (ERR_ENTITY_EXISTS)\n"
        );
        let failed = r(
            Function::UnitSweep,
            ERR_STORAGE_WRITE,
            RefusalKind::SweepFailed {
                segment: SweepSegment::Unit(b"g-b".to_vec()),
                code: 2,
                line: b"the sweep could not move one of the stray files (0 items swept before it) (ERR_STORAGE_WRITE)".to_vec(),
            },
        );
        assert_eq!(
            line_of(&failed),
            "unit.sweep: error: unit 'g-b': the sweep could not move one of the stray files (0 items swept before it) (ERR_STORAGE_WRITE)\n"
        );
        assert_eq!(exit_class(&failed), 2);
        let top = r(
            Function::UnitSweep,
            ERR_STORAGE_WRITE,
            RefusalKind::SweepFailed {
                segment: SweepSegment::Top,
                code: 1,
                line: b"the sweep could not read the top (ERR_STORAGE_READ)".to_vec(),
            },
        );
        assert_eq!(
            line_of(&top),
            "unit.sweep: error: the top of the roots: the sweep could not read the top (ERR_STORAGE_READ)\n"
        );
        assert_eq!(exit_class(&top), 1);
        let undeclared = r(
            Function::UnitSweep,
            ERR_INVALID_ARGUMENT,
            RefusalKind::SweepUndeclared,
        );
        assert_eq!(
            line_of(&undeclared),
            "unit.sweep: error: the installed unit declaration does not declare the state unsearched, so the sweep would take every unit's state for a key outside the document rules; it swept nothing (install the whole unit module first) (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&undeclared), 1);
        let unreadable = r(
            Function::UnitSweep,
            ERR_STORAGE_READ,
            RefusalKind::SweepDeclarationUnreadable,
        );
        assert_eq!(
            line_of(&unreadable),
            "unit.sweep: error: the installed unit declaration cannot be read, so the sweep cannot rule out taking the states; it swept nothing (ERR_STORAGE_READ)\n"
        );
        assert_eq!(exit_class(&unreadable), 2);
    }

    #[test]
    fn landing_failed_takes_the_drivers_body_and_its_code_class() {
        let x = r(
            Function::TaskComplete,
            ERR_STORAGE_WRITE,
            RefusalKind::LandingFailed {
                line: b"store.batch: error: action 3 (put 'a bad key'): malformed key 'a bad key' (ERR_INVALID_ARGUMENT)\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.complete: error: action 3 (put 'a bad key'): malformed key 'a bad key' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&x), 1);
        let fallback = r(
            Function::TaskDrop,
            ERR_STORAGE_WRITE,
            RefusalKind::LandingFailed {
                line: b"driver-resolver: gone\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&fallback),
            "task.drop: error: driver-resolver: gone\n"
        );
        assert_eq!(exit_class(&fallback), 2);
        let fixed = r(
            Function::TaskDrop,
            ERR_STORAGE_WRITE,
            RefusalKind::LandingFailed {
                line: b"something else\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&fixed),
            "task.drop: error: the storage layer batch failed (ERR_STORAGE_WRITE)\n"
        );
        assert_eq!(exit_class(&fixed), 2);
    }

    #[test]
    fn the_config_kinds_read_todays_lines() {
        use ctx_core::config::schema::{SchemaKind, ValueFault};
        use ctx_core::config::{ConfigKind as C, PlainFault as P};
        let cases: Vec<(C, &str)> = vec![
            (C::UnknownNamespace { namespace: b"x".to_vec() }, "config.set: error: unknown configuration namespace 'x' (ERR_ENTITY_NOT_FOUND)\n"),
            (C::DriverCollision { driver: b"d".to_vec(), key: b"k".to_vec() }, "config.set: error: driver 'd' config key 'storage.k' collides with an existing storage key (ERR_INVALID_ARGUMENT)\n"),
            (C::SchemaUnreadable { scope: Some(b"demo".to_vec()) }, "config.set: error: cannot read schema file (ERR_STORAGE_READ)\n"),
            (C::SchemaNul { scope: None }, "config.set: error: schema file contains a NUL byte (ERR_INVALID_ARGUMENT)\n"),
            (C::Schema { scope: None, kind: SchemaKind::ExpectedLine { line: 1 } }, "config.set: error: line 1: expected <key>: <required|optional> <type> ... (ERR_INVALID_ARGUMENT)\n"),
            (C::ConfigUnreadable, "config.set: error: cannot read the workspace configuration (ERR_STORAGE_READ)\n"),
            (C::ConfigNul, "config.set: error: the workspace configuration contains a NUL byte (ERR_STORAGE_READ)\n"),
            (C::ConfigNotUtf8, "config.set: error: the workspace configuration is not valid UTF-8 (ERR_STORAGE_READ)\n"),
            (C::ConfigMalformedQuoted { key: b"k".to_vec(), line: 2 }, "config.set: error: malformed quoted value for key 'k' at line 2 (ERR_INVALID_ARGUMENT)\n"),
            (C::LoadPackageRetired { key: b"package.x".to_vec(), warnings: Vec::new() }, "config.set: error: 'package.x' is retired by the extension rename; run 'ctx migrate' to rewrite package.<name> lines as extension.<name> (ERR_INVALID_ARGUMENT)\n"),
            (C::GetPackageRetired, "config.set: error: 'package.' is retired by the extension rename; run 'ctx migrate' to rewrite package.<name> lines as extension.<name> (ERR_INVALID_ARGUMENT)\n"),
            (C::GetExtensionManaged, "config.set: error: extension declarations are managed by 'ctx extension list' (ERR_INVALID_ARGUMENT)\n"),
            (C::GetCatalogManaged, "config.set: error: catalog declarations are managed by 'ctx extension catalog list' (ERR_INVALID_ARGUMENT)\n"),
            (C::GetNeedsDot { key: b"novalue".to_vec() }, "config.set: error: expected <namespace>.<key>, got 'novalue' (ERR_INVALID_ARGUMENT)\n"),
            (C::GetMalformed { key: b"a.b c".to_vec() }, "config.set: error: malformed configuration key 'a.b c' (ERR_INVALID_ARGUMENT)\n"),
            (C::GetUnknownKey { key: b"x.y".to_vec() }, "config.set: error: unknown configuration key 'x.y' (ERR_SCHEMA_VIOLATION)\n"),
            (C::GetUnset { key: b"x.y".to_vec() }, "config.set: error: configuration key 'x.y' is not set (ERR_ENTITY_NOT_FOUND)\n"),
            (C::WriteKeyEmpty { key: b"k".to_vec() }, "config.set: error: configuration key cannot be empty (ERR_INVALID_ARGUMENT)\n"),
            (C::WriteKeyPlain { key: b"k".to_vec(), fault: P::CarriageReturn }, "config.set: error: key 'k' holds a carriage return (ERR_INVALID_ARGUMENT)\n"),
            (C::WriteKeyPlain { key: b"k".to_vec(), fault: P::Newline }, "config.set: error: key 'k' holds a newline (ERR_INVALID_ARGUMENT)\n"),
            (C::WriteKeyPlain { key: b"k".to_vec(), fault: P::NotUtf8 }, "config.set: error: key 'k' is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n"),
            (C::WriteKeyMalformed { key: b"a b".to_vec() }, "config.set: error: malformed configuration key 'a b' (ERR_INVALID_ARGUMENT)\n"),
            (C::WriteValueEmpty { key: b"search.timeout".to_vec() }, "config.set: error: empty value for key 'search.timeout' (use unset to remove a key) (ERR_INVALID_ARGUMENT)\n"),
            (C::WriteValuePlain { key: b"k".to_vec(), fault: P::Newline }, "config.set: error: value for 'k' holds a newline (ERR_INVALID_ARGUMENT)\n"),
            (C::WriteUnknownKey { key: b"demo.x".to_vec() }, "config.set: error: unknown configuration key 'demo.x' (ERR_SCHEMA_VIOLATION)\n"),
            (C::WriteRequiredUnset { key: b"demo.name".to_vec() }, "config.set: error: cannot unset required configuration key 'demo.name' (ERR_SCHEMA_VIOLATION)\n"),
            (C::WriteValueSchema { key: b"demo.port".to_vec(), fault: ValueFault::NotInteger { value: b"ten".to_vec() } }, "config.set: error: key 'demo.port': takes an integer, not 'ten' (ERR_SCHEMA_VIOLATION)\n"),
            (C::WriteValueInvalid { key: b"demo.name".to_vec(), fault: ValueFault::Newline }, "config.set: error: key 'demo.name': holds a newline or carriage return (ERR_INVALID_ARGUMENT)\n"),
            (C::HookDriverManaged, "config.set: error: storage.driver belongs to the driver extension lifecycle: install a driver extension (ctx extension install <extension>) or uninstall it (ctx extension uninstall <extension>) to change it (ERR_INVALID_ARGUMENT)\n"),
            (C::HookMoveHeld, "config.set: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n"),
            (C::HookListingFailed { driver: b"held".to_vec() }, "config.set: error: the declaration listing failed, so whether the driver 'held' holds data cannot be read (ERR_STORAGE_READ)\n"),
            (C::HookHoldsData { key: b"location".to_vec(), driver: b"held".to_vec(), pkg: b"storage-held".to_vec() }, "config.set: error: storage.location belongs to the driver 'held', which holds data; to change it, uninstall its extension (ctx extension uninstall storage-held), then install it again with the new setting (ctx extension install storage-held --driver-config=location=<value>) (ERR_INVALID_ARGUMENT)\n"),
            (C::HookNamespaceNoKeys { namespace: b"unit".to_vec(), driver: b"held".to_vec() }, "config.set: error: listing the namespace 'unit' through the driver 'held' answered no key list, so whether it holds data cannot be read (ERR_STORAGE_READ)\n"),
        ];
        for (kind, expected) in cases {
            let x = r(
                Function::ConfigSet,
                kind.code(),
                RefusalKind::Config { kind },
            );
            assert_eq!(line_of(&x), expected, "{expected}");
        }
        // the exit classes: the storage read class is 2, the schema and argument classes 1
        let read = r(
            Function::ConfigSet,
            ctx_core::config::ConfigKind::ConfigUnreadable.code(),
            RefusalKind::Config {
                kind: ctx_core::config::ConfigKind::ConfigUnreadable,
            },
        );
        assert_eq!(exit_class(&read), 2);
        let schema = r(
            Function::ConfigSet,
            ctx_core::config::ConfigKind::WriteUnknownKey { key: b"x".to_vec() }.code(),
            RefusalKind::Config {
                kind: ctx_core::config::ConfigKind::WriteUnknownKey { key: b"x".to_vec() },
            },
        );
        assert_eq!(exit_class(&schema), 1);
    }

    #[test]
    fn the_entry_kinds_read_todays_lines() {
        let cases = [
            (
                RefusalKind::MalformedEntrySlug {
                    slug: b"bad slug".to_vec(),
                },
                "entry.record: error: malformed slug 'bad slug' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::KnowledgeValue,
                "entry.record: error: knowledge takes true or false (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::EpochMalformed,
                "entry.record: error: epoch takes digits (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::CloserKind { index: 2 },
                "entry.record: error: closers.2.kind takes CLOSES or SUPERSEDES (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::CloserNoTarget { index: 2 },
                "entry.record: error: closers.2 names no target (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::CloserVerdict,
                "entry.record: error: closers verdict takes done, superseded, dropped, folded, harvested, or discarded (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::CloserReasonParenthesis,
                "entry.record: error: closers reason holds a parenthesis (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::CloserVerdictWithoutReason { index: 2 },
                "entry.record: error: closers.2 carries a verdict without a reason (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::CloserTargetShape {
                    index: 1,
                    target: b"t".to_vec(),
                },
                "entry.record: error: closers.1 target 't' is not a date-slug (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::CloserFlagged {
                    target: b"t".to_vec(),
                    verdict: b"done".to_vec(),
                },
                "entry.record: error: closer target t carries KNOWLEDGE: true; close it harvested (with a --ref to the finding it landed) or discarded, not done (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::HarvestRefMissing,
                "entry.record: error: a harvested closer needs a --ref naming the finding it landed, unit#<unit>/finding/<NAME> (ERR_INVALID_ARGUMENT)\n",
            ),
        ];
        for (kind, want) in cases {
            let x = r(Function::EntryRecord, ERR_INVALID_ARGUMENT, kind);
            assert_eq!(line_of(&x), want);
        }
        let exists = r(
            Function::EntryRecord,
            ERR_ENTITY_EXISTS,
            RefusalKind::EntryExists {
                slug: b"2026-01-01-x".to_vec(),
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&exists),
            "entry.record: error: entry '2026-01-01-x' already exists in unit 'u' (ERR_ENTITY_EXISTS)\n"
        );
        assert_eq!(exit_class(&exists), 1);
        let not_found = r(
            Function::EntryRecord,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::CloserTargetMissing {
                target: b"t".to_vec(),
                unit: b"u".to_vec(),
            },
        );
        assert_eq!(
            line_of(&not_found),
            "entry.record: error: entry 't' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(exit_class(&not_found), 1);
        let flagged = r(
            Function::EntryRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::CloserFlagged {
                target: b"t".to_vec(),
                verdict: b"none".to_vec(),
            },
        );
        assert_eq!(exit_class(&flagged), 1);
    }

    #[test]
    fn the_rhythm_kinds_read_todays_bare_error_lines() {
        let cases = [
            (
                RefusalKind::RhythmMalformed {
                    value: b"probe".to_vec(),
                },
                "ERROR: RHYTHM malformed: probe (the shape: <name> <N> <GATE>)\n",
            ),
            (
                RefusalKind::RhythmNameMalformed {
                    name: b"p.b".to_vec(),
                },
                "ERROR: RHYTHM name malformed: p.b\n",
            ),
            (
                RefusalKind::RhythmStepMalformed {
                    step: b"x".to_vec(),
                },
                "ERROR: RHYTHM step malformed: x\n",
            ),
            (
                RefusalKind::RhythmGateMalformed {
                    gate: b"open".to_vec(),
                },
                "ERROR: RHYTHM gate malformed: open\n",
            ),
            (
                RefusalKind::NoSuchRhythm {
                    name: b"nosuch".to_vec(),
                },
                "ERROR: no such rhythm: nosuch (ctx rhythm list names them)\n",
            ),
            (
                RefusalKind::RhythmDeclares {
                    name: b"b".to_vec(),
                    declared: b"beta".to_vec(),
                },
                "ERROR: RHYTHM b declares @rhythm beta; a rhythm's file name and its @rhythm line must agree\n",
            ),
            (
                RefusalKind::RhythmStepMissing {
                    step: b"7".to_vec(),
                    name: b"probe".to_vec(),
                },
                "ERROR: RHYTHM step 7 not in probe\n",
            ),
            (
                RefusalKind::RhythmStepGate {
                    step: b"1".to_vec(),
                    name: b"probe".to_vec(),
                    reads: b"OPEN".to_vec(),
                    gate: b"WRONG".to_vec(),
                },
                "ERROR: RHYTHM step 1 of probe reads OPEN, not WRONG\n",
            ),
        ];
        for (kind, want) in cases {
            let x = r(Function::EntryRecord, ERR_INVALID_ARGUMENT, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(door_of(&x), want);
            assert_eq!(exit_class(&x), 1);
        }
    }

    #[test]
    fn the_rhythm_show_kinds_read_todays_labelled_lines() {
        let missing = r(
            Function::RhythmShow,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::NoSuchRhythm {
                name: b"nosuch".to_vec(),
            },
        );
        assert_eq!(
            line_of(&missing),
            "rhythm show: error: no such rhythm: nosuch (ctx rhythm list names them) (ERR_ENTITY_NOT_FOUND)\n"
        );
        assert_eq!(exit_class(&missing), 1);
        let bad = r(
            Function::RhythmShow,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RhythmShowName {
                name: b"../x".to_vec(),
            },
        );
        assert_eq!(
            line_of(&bad),
            "rhythm show: error: malformed rhythm name '../x' (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(exit_class(&bad), 1);
    }

    #[test]
    fn lane_creates_rhythm_refusal_stays_bare() {
        let x = r(
            Function::LaneCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::NoSuchRhythm {
                name: b"nosuch".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "ERROR: no such rhythm: nosuch (ctx rhythm list names them)\n"
        );
        assert_eq!(
            door_of(&x),
            "ERROR: no such rhythm: nosuch (ctx rhythm list names them)\n"
        );
    }

    #[test]
    fn the_finding_kinds_read_todays_lines() {
        let cases = [
            (
                Function::FindingAdd,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MalformedFindingName {
                    name: b"bad name".to_vec(),
                },
                "finding.add: error: malformed finding NAME 'bad name' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                Function::FindingAdd,
                ERR_INVALID_ARGUMENT,
                RefusalKind::MissingFindingName,
                "finding.add: error: missing the finding NAME (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                Function::FindingAdd,
                ERR_ENTITY_EXISTS,
                RefusalKind::FindingExists {
                    name: b"F1".to_vec(),
                    unit: b"u".to_vec(),
                },
                "finding.add: error: finding 'F1' already exists in unit 'u' (ERR_ENTITY_EXISTS)\n",
            ),
            (
                Function::FindingSupersede,
                ERR_INVALID_ARGUMENT,
                RefusalKind::SupersedesName {
                    name: b"bad name".to_vec(),
                },
                "finding.supersede: error: supersedes takes a finding NAME: 'bad name' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                Function::FindingSupersede,
                ERR_INVALID_ARGUMENT,
                RefusalKind::SupersedeArgs,
                "finding.supersede: error: finding.supersede takes the unit, OLD, and NEW (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                Function::FindingDrop,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::FindingNotFound {
                    name: b"F9".to_vec(),
                    unit: b"u".to_vec(),
                },
                "finding.drop: error: finding 'F9' not found in unit 'u' (ERR_ENTITY_NOT_FOUND)\n",
            ),
            (
                Function::FindingList,
                ERR_INVALID_ARGUMENT,
                RefusalKind::FindingListWord {
                    word: b"some".to_vec(),
                },
                "finding.list: error: finding.list takes active or all: 'some' (ERR_INVALID_ARGUMENT)\n",
            ),
        ];
        for (function, code, kind, want) in cases {
            let x = r(function, code, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(door_of(&x), want);
            assert_eq!(exit_class(&x), 1);
        }
        for (field, word) in [
            (Field::Summary, "summary"),
            (Field::Supersedes, "supersedes"),
            (Field::SupersedesReason, "supersedes_reason"),
        ] {
            let x = r(
                Function::FindingUpdate,
                ERR_INVALID_ARGUMENT,
                RefusalKind::TakesOneLine { field },
            );
            assert_eq!(
                line_of(&x),
                format!("finding.update: error: {word} takes one line (ERR_INVALID_ARGUMENT)\n")
            );
        }
    }

    #[test]
    fn the_refs_to_kinds_read_todays_lines() {
        let function = Function::SessionRefsTo;
        let cases = [
            (
                RefusalKind::RefsToTakesTarget,
                "session.refs_to: error: session.refs_to takes the target and an optional all (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::RefsToTakesAll {
                    argument: b"every".to_vec(),
                },
                "session.refs_to: error: session.refs_to takes all or nothing after the target: 'every' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                RefusalKind::MalformedTarget {
                    target: b"a/b".to_vec(),
                },
                "session.refs_to: error: malformed target 'a/b' (ERR_INVALID_ARGUMENT)\n",
            ),
        ];
        for (kind, want) in cases {
            let x = r(function, ERR_INVALID_ARGUMENT, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(door_of(&x), want);
            assert_eq!(exit_class(&x), 1);
        }
    }

    #[test]
    fn the_transfer_kinds_read_todays_lines() {
        let function = Function::Transfer;
        let cases = [
            (
                ERR_INVALID_ARGUMENT,
                RefusalKind::MalformedSelector {
                    what: SelectorWord::EntrySlug,
                    value: b"bad slug".to_vec(),
                },
                "unit.transfer: error: malformed entry slug 'bad slug' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                ERR_INVALID_ARGUMENT,
                RefusalKind::MalformedSelector {
                    what: SelectorWord::Group,
                    value: b"g.x".to_vec(),
                },
                "unit.transfer: error: malformed group 'g.x' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                ERR_INVALID_ARGUMENT,
                RefusalKind::TransferNoSelector,
                "unit.transfer: error: unit.transfer takes at least one selector: a task, a finding, an entry, or a group (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                ERR_INVALID_ARGUMENT,
                RefusalKind::TransferSameUnit {
                    unit: b"xa".to_vec(),
                },
                "unit.transfer: error: the source and the target are the same unit 'xa' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                ERR_INVALID_TRANSITION,
                RefusalKind::TransferChain {
                    name: b"F_OLD".to_vec(),
                    unit: b"xa".to_vec(),
                },
                "unit.transfer: error: finding 'F_OLD' is in a supersession chain in unit 'xa'; unit.transfer moves only a finding that neither supersedes nor is superseded (ERR_INVALID_TRANSITION)\n",
            ),
            (
                ERR_INVALID_TRANSITION,
                RefusalKind::TransferClosedEntry {
                    slug: b"e".to_vec(),
                    unit: b"xa".to_vec(),
                },
                "unit.transfer: error: entry 'e' is closed in unit 'xa'; unit.transfer moves only open entries (ERR_INVALID_TRANSITION)\n",
            ),
            (
                ERR_INVALID_TRANSITION,
                RefusalKind::TransferLegacyDuplicate {
                    slug: b"e".to_vec(),
                    unit: b"xa".to_vec(),
                },
                "unit.transfer: error: entry 'e' is a legacy duplicate in unit 'xa'; unit.transfer moves only an entry whose slug the journal holds once (ERR_INVALID_TRANSITION)\n",
            ),
            (
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::TransferEmptyGroup {
                    group: b"nosuch".to_vec(),
                    unit: b"xa".to_vec(),
                },
                "unit.transfer: error: group 'nosuch' selects no open entry in unit 'xa' (ERR_ENTITY_NOT_FOUND)\n",
            ),
            (
                ERR_STORAGE_CORRUPT,
                RefusalKind::UnitAnchorMalformed {
                    unit: b"xb".to_vec(),
                    anchor: b"B7".to_vec(),
                },
                "unit.transfer: error: unit 'xb': the state's current_anchor 'B7' is not A<N> (ERR_STORAGE_CORRUPT)\n",
            ),
        ];
        for (code, kind, want) in cases {
            let x = r(function, code, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(door_of(&x), want);
        }
        let done = r(
            function,
            ERR_INVALID_TRANSITION,
            RefusalKind::TransferDoneTask {
                slug: b"t3".to_vec(),
            },
        );
        assert_eq!(
            line_of(&done),
            "unit.transfer: error: task 't3' is DONE; unit.transfer moves only from an open status, every status but DONE (ERR_INVALID_TRANSITION)\n"
        );
        assert_eq!(exit_class(&done), 1);
        let anchor = r(
            function,
            ERR_STORAGE_CORRUPT,
            RefusalKind::UnitAnchorMalformed {
                unit: b"xb".to_vec(),
                anchor: b"B7".to_vec(),
            },
        );
        assert_eq!(exit_class(&anchor), 2);
    }

    #[test]
    fn the_private_store_reader_kinds_read_todays_lines() {
        let cases = [
            (
                Function::StoreOwn,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreReaderOwned {
                    container: b"notes".to_vec(),
                    owner: b"pkg-notes".to_vec(),
                },
                "ctx _store: error: container 'notes' is owned by extension 'pkg-notes' (choose another name: --as=container:notes=<alias>) (ERR_SCHEMA_VIOLATION)\n",
            ),
            (
                Function::StoreOwn,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreReaderOwned {
                    container: b"notes".to_vec(),
                    owner: Vec::new(),
                },
                "ctx _store: error: container 'notes' is a workspace container (choose another name: --as=container:notes=<alias>) (ERR_SCHEMA_VIOLATION)\n",
            ),
            (
                Function::StoreDrop,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreReaderNotOwned {
                    container: b"notes".to_vec(),
                    held: b"pkg-notes".to_vec(),
                },
                "ctx _store: error: container 'notes' is owned by extension 'pkg-notes' (its owning extension answers for it) (ERR_SCHEMA_VIOLATION)\n",
            ),
            (
                Function::StoreDrop,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreReaderNotOwned {
                    container: b"notes".to_vec(),
                    held: Vec::new(),
                },
                "ctx _store: error: container 'notes' is a workspace container (its owning extension answers for it) (ERR_SCHEMA_VIOLATION)\n",
            ),
        ];
        for (function, code, kind, want) in cases {
            let x = r(function, code, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(exit_class(&x), 1);
        }
    }

    #[test]
    fn out_of_turn_reads_todays_guard_line() {
        let x = r(
            Function::TaskAdd,
            ERR_CAPABILITY_UNSUPPORTED,
            RefusalKind::OutOfTurn {
                key: b"b/backlog".to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "task.add: error: the plan writes 'b/backlog' outside the units whose turn the job named (ERR_CAPABILITY_UNSUPPORTED)\n"
        );
        assert_eq!(exit_class(&x), 2);
    }

    #[test]
    fn the_store_read_kinds_read_todays_lines() {
        let cases = [
            (
                Function::StoreGet,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreContainerAbsent {
                    container: b"nope".to_vec(),
                },
                "store get: error: container 'nope' is not declared (ERR_ENTITY_NOT_FOUND)\n",
                1,
            ),
            (
                Function::StoreList,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreContainerDropped {
                    container: b"gone".to_vec(),
                },
                "store list: error: container 'gone' is dropped (ERR_ENTITY_NOT_FOUND)\n",
                1,
            ),
            (
                Function::StoreGet,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreRecordMissing {
                    container: b"ideas".to_vec(),
                    id: b"nope".to_vec(),
                },
                "store get: error: record 'ideas/nope' not found (ERR_ENTITY_NOT_FOUND)\n",
                1,
            ),
            (
                Function::StoreGet,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreRecordRetired {
                    container: b"ideas".to_vec(),
                    id: b"gone".to_vec(),
                },
                "store get: error: record 'ideas/gone' is retired (a deleted id is never handed out again) (ERR_ENTITY_NOT_FOUND)\n",
                1,
            ),
            (
                Function::StoreGet,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreMalformedId {
                    id: b"-bad".to_vec(),
                },
                "store get: error: malformed id '-bad' (letters, digits, underscore, and dash, starting with a letter or digit) (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreList,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreFilterEmpty {
                    field: b"owner".to_vec(),
                },
                "store list: error: field 'owner': an empty filter value (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreList,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreFilterUndeclared {
                    field: b"colour".to_vec(),
                    container: b"ideas".to_vec(),
                },
                "store list: error: field 'colour' is not declared in container 'ideas' (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreList,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreFilterBlock {
                    field: b"what".to_vec(),
                },
                "store list: error: field 'what' is a block field: a filter takes line fields (search finds block text) (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreList,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreFilterSet {
                    field: b"status".to_vec(),
                    value: b"MAYBE".to_vec(),
                    set: b"OPEN|PICKED|DROPPED".to_vec(),
                },
                "store list: error: field 'status': 'MAYBE' is not one of OPEN|PICKED|DROPPED (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreSearch,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreModeCannot {
                    mode: b"hybrid".to_vec(),
                    names: vec![b"exact".to_vec()],
                },
                "store search: error: mode 'hybrid' cannot answer the store (it answers: exact) (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreSearch,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreModeCannot {
                    mode: b"exact".to_vec(),
                    names: vec![],
                },
                "store search: error: mode 'exact' cannot answer the store (it answers: ) (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreSearch,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreNoLiveContainer {
                    container: b"nope".to_vec(),
                    live: vec![b"ideas".to_vec(), b"memos".to_vec()],
                },
                "store search: error: container 'nope' is not a live container (live: ideas, memos) (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreSearch,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreNoLiveType {
                    etype: b"gone".to_vec(),
                    live: vec![],
                },
                "store search: error: type 'gone' names no live container (the store's types are its containers: none) (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StoreSearch,
                ERR_STORAGE_READ,
                RefusalKind::StoreSearchMalformed,
                "store search: error: the storage layer answered a malformed search (ERR_STORAGE_READ)\n",
                2,
            ),
        ];
        for (function, code, kind, want, rc) in cases {
            let x = r(function, code, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(exit_class(&x), rc);
        }
    }

    #[test]
    fn the_store_reads_frame_the_storage_line_as_todays_helper_did() {
        let x = r(
            Function::StoreList,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::StoreGet,
                code: 2,
                line: b"store.get: error: the get answer is malformed (ERR_STORAGE_READ)\n"
                    .to_vec(),
            },
        );
        assert_eq!(
            line_of(&x),
            "store list: error: the get answer is malformed (ERR_STORAGE_READ)\n"
        );
        assert_eq!(exit_class(&x), 2);
        let driver = r(
            Function::StoreGet,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::StoreGet,
                code: 127,
                line: b"driver-resolver: the driver is gone\n".to_vec(),
            },
        );
        assert_eq!(
            line_of(&driver),
            "store get: error: driver-resolver: the driver is gone\n"
        );
        assert_eq!(exit_class(&driver), 127);
        let plain = r(
            Function::StoreSearch,
            ERR_STORAGE_READ,
            RefusalKind::ReadFailed {
                call: ReadCall::StoreSearch,
                code: 2,
                line: b"a foreign line\n".to_vec(),
            },
        );
        assert_eq!(line_of(&plain), "store search: error: a foreign line\n");
        assert_eq!(exit_class(&plain), 2);
    }

    #[test]
    fn the_store_write_kinds_read_todays_lines() {
        use ctx_core::store_text::ERR_SCHEMA_VIOLATION;
        let cases = [
            (
                Function::StorePut,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreWriteContainerAbsent {
                    container: b"nope".to_vec(),
                },
                "store put: error: container 'nope' is not declared (put containers/nope declares it) (ERR_SCHEMA_VIOLATION)\n",
                1,
            ),
            (
                Function::StoreSet,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreWriteContainerDropped {
                    container: b"gone".to_vec(),
                },
                "store set: error: container 'gone' is dropped (put containers/gone declares it again) (ERR_SCHEMA_VIOLATION)\n",
                1,
            ),
            (
                Function::StorePut,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreGeneratedTakesNoId {
                    container: b"memos".to_vec(),
                },
                "store put: error: container 'memos' mints its ids (generated): put memos takes no id (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StorePut,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreGivenTakesId {
                    container: b"ideas".to_vec(),
                },
                "store put: error: container 'ideas' takes given ids: put ideas/<id> (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
            (
                Function::StorePut,
                ERR_ENTITY_EXISTS,
                RefusalKind::StoreRecordExists {
                    container: b"items".to_vec(),
                    id: b"held".to_vec(),
                },
                "store put: error: record 'items/held' already exists (ERR_ENTITY_EXISTS)\n",
                1,
            ),
            (
                Function::StorePut,
                ERR_ENTITY_EXISTS,
                RefusalKind::StoreRecordExistsAs {
                    container: b"ideas".to_vec(),
                    id: b"alpha".to_vec(),
                    twin: b"Alpha".to_vec(),
                },
                "store put: error: record 'ideas/alpha' already exists as 'ideas/Alpha' (ids are unique whatever their case) (ERR_ENTITY_EXISTS)\n",
                1,
            ),
            (
                Function::StorePut,
                ERR_ENTITY_EXISTS,
                RefusalKind::StoreIdRetired {
                    container: b"items".to_vec(),
                    id: b"ALPHA".to_vec(),
                },
                "store put: error: id 'ALPHA' is retired in container 'items' (a deleted id is never handed out again) (ERR_ENTITY_EXISTS)\n",
                1,
            ),
            (
                Function::StorePut,
                ERR_STORAGE_WRITE,
                RefusalKind::StoreNoFreeId {
                    container: b"memos".to_vec(),
                },
                "store put: error: no free id drawn for container 'memos' in 50 draws (ERR_STORAGE_WRITE)\n",
                2,
            ),
            (
                Function::StoreSet,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreRefLacks {
                    item: b"unit#a\rb".to_vec(),
                },
                "store set: error: field 'ref' holds no item 'unit#a\\rb' (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
        ];
        for (function, code, kind, want, rc) in cases {
            let x = r(function, code, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(exit_class(&x), rc);
        }
        let out = r(
            Function::StorePut,
            ERR_CAPABILITY_UNSUPPORTED,
            RefusalKind::OutOfNamespace {
                namespace: b"store".to_vec(),
            },
        );
        assert_eq!(
            line_of(&out),
            "store put: error: the plan writes in namespace 'store' outside the namespace whose turn the job named (ERR_CAPABILITY_UNSUPPORTED)\n"
        );
        assert_eq!(exit_class(&out), 2);
    }

    #[test]
    fn the_store_delete_and_declaration_kinds_read_todays_lines() {
        use ctx_core::store_text::ERR_SCHEMA_VIOLATION;
        let cases = [
            (
                Function::StoreDelete,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreWriteContainerAbsent {
                    container: b"nope".to_vec(),
                },
                "store delete: error: container 'nope' is not declared (put containers/nope declares it) (ERR_SCHEMA_VIOLATION)\n",
                1,
            ),
            (
                Function::StoreDelete,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreWriteContainerDropped {
                    container: b"gone".to_vec(),
                },
                "store delete: error: container 'gone' is dropped (put containers/gone declares it again) (ERR_SCHEMA_VIOLATION)\n",
                1,
            ),
            (
                Function::StoreDelete,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreRecordRetired {
                    container: b"items".to_vec(),
                    id: b"gone".to_vec(),
                },
                "store delete: error: record 'items/gone' is retired (a deleted id is never handed out again) (ERR_ENTITY_NOT_FOUND)\n",
                1,
            ),
            (
                Function::StoreDelete,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreRecordMissing {
                    container: b"items".to_vec(),
                    id: b"none".to_vec(),
                },
                "store delete: error: record 'items/none' not found (ERR_ENTITY_NOT_FOUND)\n",
                1,
            ),
            (
                Function::StoreDelete,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreContainerAbsent {
                    container: b"nope".to_vec(),
                },
                "store delete: error: container 'nope' is not declared (ERR_ENTITY_NOT_FOUND)\n",
                1,
            ),
            (
                Function::StoreDelete,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreContainerAlreadyDropped {
                    container: b"gone".to_vec(),
                },
                "store delete: error: container 'gone' is already dropped (ERR_ENTITY_NOT_FOUND)\n",
                1,
            ),
            (
                Function::StoreDelete,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreContainerOwned {
                    container: b"notes".to_vec(),
                    owner: b"pkg-notes".to_vec(),
                    write: StoreOwnedWrite::Delete,
                },
                "store delete: error: container 'notes' is owned by extension 'pkg-notes' (a user write cannot delete it; its extension answers for it) (ERR_SCHEMA_VIOLATION)\n",
                1,
            ),
            (
                Function::StoreSet,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreContainerOwned {
                    container: b"notes".to_vec(),
                    owner: b"pkg-notes".to_vec(),
                    write: StoreOwnedWrite::Change,
                },
                "store set: error: container 'notes' is owned by extension 'pkg-notes' (a user write cannot change it; its extension declares it) (ERR_SCHEMA_VIOLATION)\n",
                1,
            ),
            (
                Function::StorePut,
                ERR_ENTITY_EXISTS,
                RefusalKind::StoreContainerDeclared {
                    container: b"items".to_vec(),
                },
                "store put: error: container 'items' is already declared (set containers/items changes it) (ERR_ENTITY_EXISTS)\n",
                1,
            ),
            (
                Function::StorePut,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreFieldKept {
                    field: b"owner".to_vec(),
                },
                "store put: error: field 'owner' is not declared (the store keeps it) (ERR_SCHEMA_VIOLATION)\n",
                1,
            ),
            (
                Function::StoreSet,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreDeclarationUnreadable,
                "store set: error: cannot read the declaration whole (ERR_INVALID_ARGUMENT)\n",
                1,
            ),
        ];
        for (function, code, kind, want, rc) in cases {
            let x = r(function, code, kind);
            assert_eq!(line_of(&x), want);
            assert_eq!(exit_class(&x), rc);
        }
        let out = r(
            Function::StoreDelete,
            ERR_CAPABILITY_UNSUPPORTED,
            RefusalKind::OutOfNamespace {
                namespace: b"store".to_vec(),
            },
        );
        assert_eq!(
            line_of(&out),
            "store delete: error: the plan writes in namespace 'store' outside the namespace whose turn the job named (ERR_CAPABILITY_UNSUPPORTED)\n"
        );
        assert_eq!(exit_class(&out), 2);
    }

    #[test]
    fn the_storage_data_file_rewords_the_field_sentence_identically() {
        use super::store_text_body;
        use ctx_core::store_text::StoreTextKind as K;
        let f = |s: &str| s.as_bytes().to_vec();
        let cases = vec![
            K::FieldNameShape { field: f("a") },
            K::FieldReserved { field: f("json") },
            K::FieldTwice { field: f("a") },
            K::FieldTrailingBlank { field: f("a") },
            K::FieldDoubledBlank { field: f("a") },
            K::FieldGrammar { field: f("a") },
            K::FieldPresence {
                field: f("a"),
                word: f("need"),
            },
            K::FieldShape {
                field: f("a"),
                word: f("wide"),
            },
            K::FieldOneOfEmpty { field: f("a") },
            K::FieldOneOfValueEmpty {
                field: f("a"),
                set: f("A||B"),
            },
            K::FieldClauseAfterOneOf {
                field: f("a"),
                word: f("list"),
            },
            K::FieldDefaultEmpty { field: f("a") },
            K::FieldUnknownClause {
                field: f("a"),
                rest: f("wide"),
            },
            K::FieldBlockList { field: f("a") },
            K::FieldBlockOneOf { field: f("a") },
            K::FieldBlockDefault { field: f("a") },
            K::FieldListDefault { field: f("a") },
            K::FieldRequiredDefault { field: f("a") },
            K::FieldTodayOneOf { field: f("a") },
            K::FieldDefaultNotInSet {
                field: f("a"),
                default: f("Z"),
                set: f("X|Y"),
            },
        ];
        for kind in cases {
            assert_eq!(
                ctx_storage::datafile::field_body(&kind),
                store_text_body(&kind, 0),
                "{kind:?}"
            );
        }
    }
}

#[cfg(test)]
mod refused_form_tests {
    use crate::refusal::{exit_class, line, Form};
    use ctx_core::contract::{
        Function, Refusal, RefusalKind, ERR_CAPABILITY_UNSUPPORTED, ERR_INVALID_ARGUMENT,
    };

    #[test]
    fn the_repeated_lack_kind_renders_in_line_and_refused_forms() {
        let r = Refusal::new(
            Function::RecordLoad,
            ERR_CAPABILITY_UNSUPPORTED,
            RefusalKind::RepeatedLack {
                lack: b"get u/a".to_vec(),
            },
        );
        let expected = b"load: error: the job asked again for a lack already answered: get u/a (ERR_CAPABILITY_UNSUPPORTED)\n";
        assert_eq!(line(&r, Form::Line), expected);
        assert_eq!(line(&r, Form::Refused), expected);
        assert_eq!(exit_class(&r), 2);
    }

    #[test]
    fn the_refused_form_prints_the_pinned_line_with_no_code_suffix() {
        let r = Refusal::new(
            Function::RecordUnitBegin,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordCommand {
                act: b"begin".to_vec(),
                why: b"objective is required".to_vec(),
                next: b"say what the unit is for (--objective=\"...\")".to_vec(),
            },
        );
        assert_eq!(
            line(&r, Form::Refused),
            b"refused: begin: objective is required; say what the unit is for (--objective=\"...\")\n"
        );
        assert!(!String::from_utf8_lossy(&line(&r, Form::Refused)).contains("ERR_"));
        let empty_next = Refusal::new(
            Function::RecordUnitClose,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordCommand {
                act: b"close".to_vec(),
                why: b"outcome is required".to_vec(),
                next: Vec::new(),
            },
        );
        assert_eq!(
            line(&empty_next, Form::Refused),
            b"refused: close: outcome is required\n"
        );
    }

    #[test]
    fn the_refused_form_prints_an_unlabelled_line_with_no_act() {
        let r = Refusal::new(
            Function::RecordScopeBegin,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordCommand {
                act: Vec::new(),
                why: b"unit u is closed".to_vec(),
                next: b"a write needs it reopened (ctx unit reopen u)".to_vec(),
            },
        );
        assert_eq!(
            line(&r, Form::Refused),
            b"refused: unit u is closed; a write needs it reopened (ctx unit reopen u)\n"
        );
    }

    #[test]
    fn existing_record_write_lines_are_unchanged_by_the_refused_form() {
        let r = Refusal::new(
            Function::RecordWrite,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordRemovalNoReason,
        );
        assert_eq!(
            line(&r, Form::Line),
            b"record.write: error: a removal carries its reason (ERR_INVALID_ARGUMENT)\n"
        );
        assert_eq!(
            line(&r, Form::Door),
            b"record.write: error: a removal carries its reason (ERR_INVALID_ARGUMENT)\n"
        );
    }
}
