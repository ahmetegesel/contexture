//! The four pure store rules: the key rule and key pattern grammar, the module data declaration
//! parser and field validator, the exact search engine over scan values, and the store health
//! verdict table. Each is a pure check with no dependency, file, environment, clock, process, or
//! stream; storage delegates to these functions and renders today's exact bytes.

pub mod condition;
pub mod declaration;
pub mod health;
pub mod key;
pub mod search;

pub use condition::{wire_conditions, ConditionRefusal};
pub use declaration::{
    check_declaration_fields, parse_declaration, Declaration, DeclarationRefusal, FieldLineRefusal,
};
pub use health::{health_verdict, HealthDetail, HealthFacts, HealthState, HealthVerdict};
pub use key::{
    admits, doc_pattern_ok, ends_multi, ends_with_suffix, is_multi_placeholder, is_placeholder,
    key_admits, key_ok, key_pattern_admits, key_pattern_ok, list_prefix_ok, list_prefix_ok_for,
    multi, namespace_ok, pattern_admits, seg_ok, segments, whole_prefix_ok, KeyFacts,
    KeyPatternRefusal, SUFFIX_CAP,
};
pub use search::{
    check_registered_mode, check_search_limit, check_search_mode, exact_search, query_from_lines,
    search_answer, DocumentRule, Engine, EngineHit, SearchHit, SearchRefusal, SearchResult,
    SearchSchema,
};
