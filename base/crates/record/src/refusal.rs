//! The one renderer of the core's refusals: today's exact sentence made from the refusal's kind
//! and the values it carries, wrapped in its two forms. The command line's form opens with the
//! task verb's words for the address refusals and the function's name otherwise, and ends with the
//! code after the sentence; the data door's form opens with the function's name alone. A storage
//! line carries its own body, so no code is appended to it. The core composes no sentence of its
//! own; this module holds every refusal byte, and its tests pin one for each kind.

use ctx_core::contract::{Bytes, Field, Function, ReadCall, Refusal, RefusalKind};
use ctx_core::text::{escape, q_join};

/// Which caller's line this is: the command line's label with the code after the sentence, or the
/// data door's function name with none of the verb's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Line,
    Door,
}

/// The whole line, its newline included.
pub fn line(r: &Refusal, form: Form) -> Vec<u8> {
    let mut out = q_join(&[&label(r, form), b": error: ", &body(r)]);
    match &r.kind {
        // the storage's body carries its own code (or the fixed fallback does), as today
        RefusalKind::ReadFailed { .. } | RefusalKind::LandingFailed { .. } => {}
        _ => {
            out.extend_from_slice(b" (");
            out.extend_from_slice(r.code.as_bytes());
            out.push(b')');
        }
    }
    out.push(b'\n');
    out
}

/// The line's opening label: the function's name at the door; at the command line the task verb's
/// words for an address refusal, as the app printed it before the walk moved into the core, and
/// the function's name for every other kind.
pub fn label(r: &Refusal, form: Form) -> Vec<u8> {
    if form == Form::Line && is_address(&r.kind) {
        match r.function {
            Function::TaskAdd => return b"task add".to_vec(),
            Function::TaskUpdate => return b"task update".to_vec(),
            _ => {}
        }
    }
    r.function.name().to_vec()
}

fn is_address(kind: &RefusalKind) -> bool {
    matches!(
        kind,
        RefusalKind::RefTargetMissing { .. }
            | RefusalKind::RefOwnerNotInstalled { .. }
            | RefusalKind::RefOwnerNoGetVerb { .. }
    )
}

/// The sentence today's line carries, without label, code, or newline.
pub fn body(r: &Refusal) -> Vec<u8> {
    match &r.kind {
        RefusalKind::MalformedUnit { unit } => q_join(&[b"malformed unit '", unit, b"'"]),
        RefusalKind::MissingUnit => b"missing the unit".to_vec(),
        RefusalKind::MissingTaskSlug => b"missing the task slug".to_vec(),
        RefusalKind::UnitNotFound { unit } => q_join(&[b"unit '", unit, b"' not found"]),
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
        RefusalKind::MalformedListCount { key } => {
            q_join(&[b"malformed list count ", key, b".count"])
        }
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
        RefusalKind::ReadFailed { call, line, .. } => storage_body(*call, line),
        RefusalKind::LandingFailed { line } => storage_body(ReadCall::Batch, line),
        RefusalKind::OutOfTurn { key } => q_join(&[
            b"the plan writes '",
            key,
            b"' outside the units whose turn the job named",
        ]),
    }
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
    }
}

/// The exit class today's line ends with: the storage call's own code for a failed read, the
/// driver's trailing code (else the storage write class) for a landing, and the code's class for
/// every other kind.
pub fn exit_class(r: &Refusal) -> i32 {
    match &r.kind {
        RefusalKind::ReadFailed { code, .. } => *code,
        RefusalKind::LandingFailed { line } => {
            let body = storage_body(ReadCall::Batch, line);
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
/// fixed fallback for the call.
fn storage_body(call: ReadCall, stderr: &[u8]) -> Vec<u8> {
    let (word, fallback): (&[u8], &[u8]) = match call {
        ReadCall::Get => (
            b"store.get",
            b"the storage layer read failed (ERR_STORAGE_READ)",
        ),
        ReadCall::List => (
            b"store.list",
            b"the storage layer list failed (ERR_STORAGE_READ)",
        ),
        ReadCall::Batch => (
            b"store.batch",
            b"the storage layer batch failed (ERR_STORAGE_WRITE)",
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
        Field, Function, ReadCall, Refusal, RefusalKind, ERR_CAPABILITY_UNSUPPORTED,
        ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
        ERR_STORAGE_CORRUPT, ERR_STORAGE_READ, ERR_STORAGE_WRITE, ERR_UNIT_CLOSED,
    };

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
}
