//! The docs extension's 25 container declarations, exactly as table 5 sections 3 and 5.26
//! state them, and their shipped declaration record files under the module's `declarations/`
//! folder. Every docs container has minting `given`, no moves lines, and no `remove: "never"`
//! line, because every docs record may be removed with a reason and a trace. The containers whose
//! names today's docs verbs give back declare `remove: "free"` (every container but pitfalls,
//! which holds a removed pitfall's id retired); the four mechanical fields follow the declared
//! fields and are not listed among them.

use crate::records::{Decl, DeclField, FieldShape, Mechanical};

/// The twenty-five container names in the table's order.
pub const CONTENTS: [&str; 25] = [
    "doc",
    "member_source",
    "rule",
    "responsibilities",
    "contract",
    "dependencies",
    "edges",
    "pitfalls",
    "patterns",
    "see_also",
    "members",
    "components",
    "layers",
    "stages",
    "deployables",
    "data_flow",
    "dependency_rules",
    "run",
    "build",
    "test",
    "debug",
    "observability",
    "areas",
    "caveats",
    "repo_version",
];

/// The birth/change time every shipped declaration carries until the installer fills its own.
pub const DECL_TIME: &str = "2026-12-25T08:00:00.000000Z";

fn required(name: &str) -> DeclField {
    DeclField {
        name: name.to_string(),
        required: true,
        shape: FieldShape::Line,
        one_of: Vec::new(),
        default: None,
        never: false,
    }
}

fn optional(name: &str) -> DeclField {
    DeclField {
        name: name.to_string(),
        required: false,
        shape: FieldShape::Line,
        one_of: Vec::new(),
        default: None,
        never: false,
    }
}

fn never(mut field: DeclField) -> DeclField {
    field.never = true;
    field
}

fn required_never(name: &str) -> DeclField {
    never(required(name))
}

fn optional_never(name: &str) -> DeclField {
    never(optional(name))
}

fn one_of(name: &str, values: &[&str], is_never: bool) -> DeclField {
    let mut field = required(name);
    field.one_of = values.iter().map(|v| (*v).to_string()).collect();
    if is_never {
        field.never = true;
    }
    field
}

fn list(name: &str, is_required: bool) -> DeclField {
    DeclField {
        name: name.to_string(),
        required: is_required,
        shape: FieldShape::List,
        one_of: Vec::new(),
        default: None,
        never: false,
    }
}

fn block(name: &str, is_required: bool) -> DeclField {
    DeclField {
        name: name.to_string(),
        required: is_required,
        shape: FieldShape::Block,
        one_of: Vec::new(),
        default: None,
        never: false,
    }
}

fn original_block() -> DeclField {
    DeclField {
        name: "original".to_string(),
        required: false,
        shape: FieldShape::Block,
        one_of: Vec::new(),
        default: None,
        never: true,
    }
}

fn decl(parent: &str, name: &str, description: &str, mut fields: Vec<DeclField>) -> Decl {
    fields.push(original_block());
    Decl {
        module: "docs".to_string(),
        parent: parent.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        minting: "given".to_string(),
        fields,
        moves: Vec::new(),
        remove: Some("free".to_string()),
        mechanical: Mechanical::at_birth(DECL_TIME),
    }
}

/// The pitfalls container is the one docs container whose removed name stays retired: its id
/// retires, never recycled, so its declaration carries no remove line.
fn decl_retired(parent: &str, name: &str, description: &str, fields: Vec<DeclField>) -> Decl {
    let mut d = decl(parent, name, description, fields);
    d.remove = None;
    d
}

fn doc() -> Decl {
    decl(
        "",
        "doc",
        "a doc of the corpus: its header fields and its piece records",
        vec![
            one_of(
                "kind",
                &[
                    "capability",
                    "structural",
                    "cross-cutting",
                    "catalog",
                    "conventions",
                    "architecture",
                    "operational",
                    "overview",
                ],
                false,
            ),
            required_never("slug"),
            required_never("repo"),
            optional("role"),
            required("description"),
            list("sources", false),
            list("keywords", false),
            optional("upstream"),
            optional("parent"),
            list("children", false),
        ],
    )
}

fn member_source() -> Decl {
    decl(
        "doc",
        "member_source",
        "a doc's @member_source map block: its pattern and sources",
        vec![required("pattern"), list("sources", true)],
    )
}

fn rule() -> Decl {
    decl(
        "doc",
        "rule",
        "a @rule block of a conventions doc: its shown id and thirteen rule fields",
        vec![
            required_never("id"),
            one_of("directive", &["must", "should", "never"], false),
            required("statement"),
            one_of("status", &["followed", "aspirational", "violated"], false),
            one_of("prevalence", &["universal", "dominant", "rare"], false),
            one_of("layer", &["workspace", "repo"], false),
            one_of("provenance", &["extracted", "ratified"], false),
            optional("scope"),
            optional("exception"),
            optional("caution"),
            list("enforced_at", false),
            required("evidence"),
            optional("anti"),
            optional("good"),
        ],
    )
}

fn responsibilities() -> Decl {
    decl(
        "doc",
        "responsibilities",
        "an entry of a doc's @responsibilities block",
        vec![required("text"), optional_never("id")],
    )
}

fn contract() -> Decl {
    decl(
        "doc",
        "contract",
        "an entry of a doc's @contract block",
        vec![
            required("rule"),
            optional_never("id"),
            required("evidence"),
            block("detail", false),
            list("absence_scope", false),
        ],
    )
}

fn dependencies() -> Decl {
    decl(
        "doc",
        "dependencies",
        "an entry of a doc's @dependencies block",
        vec![
            required_never("target"),
            one_of("nature", &["internal", "external"], false),
            required("why"),
        ],
    )
}

fn edges() -> Decl {
    decl(
        "doc",
        "edges",
        "an entry of a doc's @edges block",
        vec![
            one_of("direction", &["exposes", "consumes"], true),
            one_of(
                "via",
                &[
                    "http", "graphql", "amqp", "grpc", "ftp", "ws", "events", "streams",
                ],
                false,
            ),
            required_never("key"),
            required("detail"),
        ],
    )
}

fn pitfalls() -> Decl {
    decl_retired(
        "doc",
        "pitfalls",
        "an entry of a doc's @pitfalls block",
        vec![
            required_never("id"),
            required("summary"),
            one_of(
                "class",
                &["bug", "tech-debt", "gotcha", "drift-risk"],
                false,
            ),
            one_of("severity", &["low", "medium", "high", "critical"], false),
            required("trigger"),
            required("consequence"),
            required("evidence"),
        ],
    )
}

fn patterns() -> Decl {
    decl(
        "doc",
        "patterns",
        "an entry of a doc's @patterns block",
        vec![
            required_never("name"),
            required("mechanic"),
            list("where", true),
            optional("gotcha"),
            optional("diverges_from_convention"),
        ],
    )
}

fn see_also() -> Decl {
    decl(
        "doc",
        "see_also",
        "an entry of a doc's @see_also block",
        vec![required_never("ref"), required("why")],
    )
}

fn members() -> Decl {
    decl(
        "doc",
        "members",
        "an entry of a catalog doc's @members block",
        vec![
            required_never("name"),
            required("note"),
            list("sources", true),
        ],
    )
}

fn components() -> Decl {
    decl(
        "doc",
        "components",
        "an entry of an architecture doc's @components block",
        vec![
            required_never("name"),
            required("repo"),
            required("kind"),
            required("stack"),
            required("responsibilities"),
            list("sources", false),
        ],
    )
}

fn layers() -> Decl {
    decl(
        "doc",
        "layers",
        "an entry of an architecture doc's @layers block",
        vec![
            required_never("name"),
            required("order"),
            required("responsibilities"),
            list("allowed_dependencies", true),
            list("path_patterns", true),
        ],
    )
}

fn stages() -> Decl {
    decl(
        "doc",
        "stages",
        "an entry of an architecture doc's @stages block",
        vec![
            required_never("stage"),
            required("order"),
            required("description"),
            required("evidence"),
        ],
    )
}

fn deployables() -> Decl {
    decl(
        "doc",
        "deployables",
        "an entry of an architecture doc's @deployables block",
        vec![
            required_never("name"),
            required("type"),
            required("runtime"),
            required("entrypoint"),
            required("evidence"),
            block("detail", true),
        ],
    )
}

fn data_flow() -> Decl {
    decl(
        "doc",
        "data_flow",
        "an entry of an architecture doc's @data_flow block",
        vec![
            required_never("from"),
            required_never("to"),
            required("evidence"),
            block("detail", true),
        ],
    )
}

fn dependency_rules() -> Decl {
    decl(
        "doc",
        "dependency_rules",
        "an entry of an architecture doc's @dependency_rules block",
        vec![
            required("rule"),
            required("evidence"),
            block("detail", true),
        ],
    )
}

fn step_block(name: &str) -> Decl {
    decl(
        "doc",
        name,
        &format!("an entry of an operational doc's @{name} block"),
        vec![
            required_never("step"),
            required("evidence"),
            block("detail", true),
        ],
    )
}

fn areas() -> Decl {
    decl(
        "doc",
        "areas",
        "an entry of an overview doc's @areas block",
        vec![
            required_never("area"),
            one_of("axis", &["mechanism", "capability"], false),
            required("overview"),
            required("points_to"),
        ],
    )
}

fn caveats() -> Decl {
    decl(
        "doc",
        "caveats",
        "an entry of an overview doc's @caveats block",
        vec![required_never("id"), required("text")],
    )
}

fn repo_version() -> Decl {
    decl(
        "",
        "repo_version",
        "one record per repo whose docs are written: the docs write guard",
        vec![required_never("repo"), required("version")],
    )
}

/// All twenty-five declarations in the table's order.
#[must_use]
pub fn all() -> Vec<Decl> {
    vec![
        doc(),
        member_source(),
        rule(),
        responsibilities(),
        contract(),
        dependencies(),
        edges(),
        pitfalls(),
        patterns(),
        see_also(),
        members(),
        components(),
        layers(),
        stages(),
        deployables(),
        data_flow(),
        dependency_rules(),
        run(),
        build(),
        test(),
        debug(),
        observability(),
        areas(),
        caveats(),
        repo_version(),
    ]
}

fn run() -> Decl {
    step_block("run")
}

fn build() -> Decl {
    step_block("build")
}

fn test() -> Decl {
    step_block("test")
}

fn debug() -> Decl {
    step_block("debug")
}

fn observability() -> Decl {
    step_block("observability")
}

/// One declaration by container name.
#[must_use]
pub fn by_name(name: &str) -> Option<Decl> {
    all().into_iter().find(|decl| decl.name == name)
}

/// The shipped declaration file's bytes: the declaration record emitted in canonical order.
#[must_use]
pub fn file_bytes(name: &str) -> Option<Vec<u8>> {
    by_name(name).map(|decl| decl.emit())
}

/// Every declaration's shipped file sibling (name, bytes).
#[must_use]
pub fn files() -> Vec<(String, Vec<u8>)> {
    all()
        .into_iter()
        .map(|decl| (decl.name.clone(), decl.emit()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_twenty_five_declarations() {
        let all = all();
        assert_eq!(all.len(), 25);
        assert_eq!(
            all.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
            CONTENTS.to_vec()
        );
        for decl in &all {
            assert_eq!(decl.module, "docs");
            assert_eq!(decl.minting, "given");
            assert!(!decl.remove_never());
            if decl.name == "pitfalls" {
                assert_eq!(decl.remove, None);
            } else {
                assert!(decl.remove_free(), "{}", decl.name);
            }
            assert!(decl.moves.is_empty());
            assert!(!decl.fields.iter().any(|f| f.name.starts_with('_')));
        }
    }

    #[test]
    fn every_declaration_round_trips_its_emitted_bytes() {
        for decl in all() {
            let bytes = decl.emit();
            let parsed = Decl::parse(&bytes).expect("parse back");
            assert_eq!(parsed, decl, "{}", decl.name);
        }
    }
}
