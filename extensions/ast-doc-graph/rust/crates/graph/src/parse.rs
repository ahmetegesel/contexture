//! Parsing one TypeScript file with oxc.

use std::fmt;
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_parser::Parser;
use oxc_span::SourceType;

/// A parse refusal, named with the file and the parser's first diagnostic.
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
    if let Some(error) = ret.errors.first() {
        return Err(ParseError {
            message: format!("{}: {error}", path.display()),
        });
    }
    Ok(f(&ret.program))
}
