//! Parsing one TypeScript file with oxc.

use std::fmt;
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_parser::Parser;
use oxc_span::SourceType;

/// A file the extractor cannot read or name a source type for. A syntax error
/// is not this error: it recovers instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parse one file and run `f` over the resulting program. The allocator and
/// the program live only for the call, so nothing borrowed escapes it.
///
/// A syntax error never refuses the file. The compiler API extractor parses
/// with recovery and emits whatever the recovered tree declares, with no
/// diagnostic; the port keeps that policy, so one malformed source cannot fail
/// a full index. The recovered rows can differ from the compiler API's own
/// recovery, and the graph is derived and rebuildable.
pub fn with_program<R>(
    path: &Path,
    source: &str,
    f: impl FnOnce(&Program<'_>) -> R,
) -> Result<R, ParseError> {
    let source_type = SourceType::from_path(path).map_err(|error| ParseError {
        message: format!("{}: unsupported source type: {error}", path.display()),
    })?;
    let allocator = Allocator::default();
    let ret = Parser::new(&allocator, source, source_type).parse();
    Ok(f(&ret.program))
}
