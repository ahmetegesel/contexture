//! The header-source glob rule the owner query and the check share: a source claims a path when
//! the path equals it or matches the pattern its glob spelling names, the more specific of two
//! claiming sources wins, and the spelling is read exactly as `docs-glob.awk` reads it, so the
//! two verbs answer one owner. The pattern is the shell's translation of the glob (`*`, `**`,
//! `**/`, `{a,b}`) applied to a regular expression, and every other character keeps the regular
//! expression meaning the shell's `~` gave it.

/// One item of a bracket expression.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ClassItem {
    /// One byte.
    Byte(u8),
    /// A range's endpoints, inclusive.
    Range(u8, u8),
    /// A POSIX character class (`[:alpha:]`), the shell's ERE reads it in the C locale.
    Posix(PosixClass),
}

/// The POSIX character classes the shell's ERE accepts inside a bracket expression; the names
/// and the C locale's byte sets, so a class matches exactly what the awk engine matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PosixClass {
    /// Letters and digits.
    Alnum,
    /// Letters.
    Alpha,
    /// Space and tab.
    Blank,
    /// Control bytes.
    Cntrl,
    /// Decimal digits.
    Digit,
    /// Visible bytes.
    Graph,
    /// Lower-case letters.
    Lower,
    /// Visible bytes and space.
    Print,
    /// Punctuation.
    Punct,
    /// Whitespace.
    Space,
    /// Upper-case letters.
    Upper,
    /// Hexadecimal digits.
    Xdigit,
}

impl PosixClass {
    /// The class a name spells, or `None` when the shell's ERE refused it.
    fn parse(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"alnum" => Self::Alnum,
            b"alpha" => Self::Alpha,
            b"blank" => Self::Blank,
            b"cntrl" => Self::Cntrl,
            b"digit" => Self::Digit,
            b"graph" => Self::Graph,
            b"lower" => Self::Lower,
            b"print" => Self::Print,
            b"punct" => Self::Punct,
            b"space" => Self::Space,
            b"upper" => Self::Upper,
            b"xdigit" => Self::Xdigit,
            _ => return None,
        })
    }

    /// Whether the class holds one byte, as POSIX defines it in the C locale.
    fn holds(self, b: u8) -> bool {
        match self {
            Self::Alnum => b.is_ascii_alphanumeric(),
            Self::Alpha => b.is_ascii_alphabetic(),
            Self::Blank => matches!(b, b' ' | b'\t'),
            Self::Cntrl => b < 0x20 || b == 0x7f,
            Self::Digit => b.is_ascii_digit(),
            Self::Graph => (0x21..=0x7e).contains(&b),
            Self::Lower => b.is_ascii_lowercase(),
            Self::Print => (0x20..=0x7e).contains(&b),
            Self::Punct => b.is_ascii_punctuation(),
            Self::Space => matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'),
            Self::Upper => b.is_ascii_uppercase(),
            Self::Xdigit => b.is_ascii_hexdigit(),
        }
    }
}

/// A parsed regular expression: the shell's ERE over bytes, the subset a source glob reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    /// No text.
    Empty,
    /// One literal byte.
    Byte(u8),
    /// Any one byte.
    Any,
    /// A bracket expression.
    Class {
        /// Whether the expression is negated (`[^...]`).
        negated: bool,
        /// The items, in spelling order.
        items: Vec<ClassItem>,
    },
    /// The start of the text.
    Start,
    /// The end of the text.
    End,
    /// A concatenation, in order.
    Seq(Vec<Node>),
    /// An alternation.
    Alt(Vec<Node>),
    /// A repetition of one node.
    Repeat {
        /// The repeated node.
        node: Box<Node>,
        /// The least number of repetitions.
        min: usize,
        /// The most, absent for an unbounded repetition.
        max: Option<usize>,
    },
}

/// A pattern that could not be read: the shell's awk dies on a malformed regular expression, so
/// a source that reaches it matches nothing here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobError {
    /// What could not be read.
    pub what: String,
}

impl std::fmt::Display for GlobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.what)
    }
}

impl std::error::Error for GlobError {}

/// The glob spellings of one `sources:` list: split at the commas outside braces and brackets,
/// each item trimmed of spaces and quotes, empty items dropped (`split_sources`).
#[must_use]
pub fn split_sources(text: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut current: Vec<u8> = Vec::new();
    for &b in text {
        match b {
            b'{' | b'[' => {
                depth += 1;
                current.push(b);
            }
            b'}' | b']' => {
                depth -= 1;
                current.push(b);
            }
            b',' if depth == 0 => {
                let item = trim_quotes(&current);
                if !item.is_empty() {
                    out.push(item);
                }
                current.clear();
            }
            _ => current.push(b),
        }
    }
    let item = trim_quotes(&current);
    if !item.is_empty() {
        out.push(item);
    }
    out
}

fn trim_quotes(item: &[u8]) -> Vec<u8> {
    let mut start = 0;
    let mut end = item.len();
    while start < end && is_trim(item[start]) {
        start += 1;
    }
    while end > start && is_trim(item[end - 1]) {
        end -= 1;
    }
    item[start..end].to_vec()
}

fn is_trim(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r' | b'"' | b'\'')
}

/// The regular expression the shell's `glob_to_regex` builds from a source glob: `.` escaped,
/// `{a,b}` an alternation, `**/` optional folders, `**` any text, `*` any run without a slash,
/// anchored at both ends.
#[must_use]
pub fn to_regex(glob: &[u8]) -> Vec<u8> {
    let mut text = replace(glob, b".", b"[.]");
    text = expand_braces(&text);
    text = replace(&text, b"**/", &[1]);
    text = replace(&text, b"**", &[2]);
    text = replace(&text, b"*", b"[^/]*");
    text = replace(&text, &[1], b"(.*/)?");
    text = replace(&text, &[2], b".*");
    let mut out = Vec::with_capacity(text.len() + 2);
    out.push(b'^');
    out.extend_from_slice(&text);
    out.push(b'$');
    out
}

/// A byte sequence with every non-overlapping `from` replaced; the replacement is not rescanned,
/// as awk's `gsub` leaves it.
fn replace(input: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    if from.is_empty() {
        return input.to_vec();
    }
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        if input[at..].starts_with(from) {
            out.extend_from_slice(to);
            at += from.len();
        } else {
            out.push(input[at]);
            at += 1;
        }
    }
    out
}

/// The first innermost `{...}` group replaced by an alternation, repeated until none is left
/// (`glob_to_regex`'s brace loop).
fn expand_braces(input: &[u8]) -> Vec<u8> {
    let mut text = input.to_vec();
    loop {
        let Some((start, end)) = first_brace(&text) else {
            return text;
        };
        let mut inside = Vec::with_capacity(end - start);
        for &b in &text[start + 1..end] {
            inside.push(if b == b',' { b'|' } else { b });
        }
        let mut next = Vec::with_capacity(text.len());
        next.extend_from_slice(&text[..start]);
        next.push(b'(');
        next.extend_from_slice(&inside);
        next.push(b')');
        next.extend_from_slice(&text[end + 1..]);
        text = next;
    }
}

fn first_brace(text: &[u8]) -> Option<(usize, usize)> {
    let mut at = 0;
    while at < text.len() {
        if text[at] == b'{' {
            let mut end = at + 1;
            while end < text.len() && text[end] != b'}' && text[end] != b'{' {
                end += 1;
            }
            if end < text.len() && text[end] == b'}' {
                return Some((at, end));
            }
        }
        at += 1;
    }
    None
}

/// The literal part before the first wildcard: the bytes before the first `*` or `{`
/// (`source_literal`).
#[must_use]
pub fn source_literal(glob: &[u8]) -> usize {
    glob.iter()
        .position(|&b| b == b'*' || b == b'{')
        .unwrap_or(glob.len())
}

/// The head every path a source can claim starts with (`source_prefix`).
#[must_use]
pub fn source_prefix(glob: &[u8]) -> Vec<u8> {
    if glob.contains(&b'|') {
        return Vec::new();
    }
    let literal = &glob[..source_literal(glob)];
    let Some(at) = literal
        .iter()
        .position(|&b| matches!(b, b'+' | b'(' | b'[' | b'?' | b'^' | b'$' | b'\\'))
    else {
        return literal.to_vec();
    };
    let keep = at.saturating_sub(1);
    literal[..keep].to_vec()
}

/// How many wildcard openers a source holds (`source_wildcards`).
#[must_use]
pub fn source_wildcards(glob: &[u8]) -> usize {
    glob.iter().filter(|&&b| b == b'*' || b == b'{').count()
}

/// Whether `a` claims a path more specifically than `b`: the longer literal part first, then
/// the fewer wildcards; a tie beats nothing (`source_beats`).
#[must_use]
pub fn source_beats(a: &[u8], b: &[u8]) -> bool {
    let (la, lb) = (source_literal(a), source_literal(b));
    if la != lb {
        return la > lb;
    }
    source_wildcards(a) < source_wildcards(b)
}

/// Whether a path is claimed by a source: the exact spelling, or the translated pattern
/// (`source_matches`). A pattern the shell's regex refuses matches nothing.
#[must_use]
pub fn source_matches(path: &[u8], glob: &[u8]) -> bool {
    if path == glob {
        return true;
    }
    match parse(&to_regex(glob)) {
        Ok(node) => matches_node(&node, path),
        Err(_) => false,
    }
}

/// Parse the translated pattern into its tree.
///
/// # Errors
///
/// An unterminated group or bracket expression, or a trailing backslash.
fn parse(pattern: &[u8]) -> Result<Node, GlobError> {
    let mut p = Parser {
        text: pattern,
        at: 0,
    };
    let node = p.alt()?;
    if p.at != pattern.len() {
        return Err(GlobError {
            what: format!("unexpected '{}'", p.text[p.at] as char),
        });
    }
    Ok(node)
}

/// Whether the pattern matches the whole text, its anchors included.
#[must_use]
fn matches_node(node: &Node, text: &[u8]) -> bool {
    match_at(node, text, 0, &mut |at| at == text.len())
}

fn match_at(node: &Node, text: &[u8], at: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    match node {
        Node::Empty => k(at),
        Node::Byte(b) => text.get(at) == Some(b) && k(at + 1),
        Node::Any => at < text.len() && k(at + 1),
        Node::Start => at == 0 && k(at),
        Node::End => at == text.len() && k(at),
        Node::Class { negated, items } => {
            let Some(&b) = text.get(at) else { return false };
            let hit = items.iter().any(|item| match item {
                ClassItem::Byte(c) => *c == b,
                ClassItem::Range(a, z) => *a <= b && b <= *z,
                ClassItem::Posix(class) => class.holds(b),
            });
            (hit != *negated) && k(at + 1)
        }
        Node::Seq(nodes) => match_seq(nodes, text, at, k),
        Node::Alt(nodes) => nodes.iter().any(|n| match_at(n, text, at, k)),
        Node::Repeat { node, min, max } => repeat_at(node, *min, *max, 0, text, at, k),
    }
}

fn match_seq(nodes: &[Node], text: &[u8], at: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    match nodes.split_first() {
        None => k(at),
        Some((first, rest)) => {
            match_at(first, text, at, &mut |next| match_seq(rest, text, next, k))
        }
    }
}

fn repeat_at(
    node: &Node,
    min: usize,
    max: Option<usize>,
    done: usize,
    text: &[u8],
    at: usize,
    k: &mut dyn FnMut(usize) -> bool,
) -> bool {
    if max.is_none_or(|m| done < m) && done <= text.len() {
        let more = match_at(node, text, at, &mut |next| {
            if next == at {
                return false;
            }
            repeat_at(node, min, max, done + 1, text, next, k)
        });
        if more {
            return true;
        }
    }
    done >= min && k(at)
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn alt(&mut self) -> Result<Node, GlobError> {
        let mut branches = vec![self.seq()?];
        while self.peek() == Some(b'|') {
            self.at += 1;
            branches.push(self.seq()?);
        }
        if branches.len() == 1 {
            branches.pop().ok_or_else(|| GlobError {
                what: "an empty alternation".to_string(),
            })
        } else {
            Ok(Node::Alt(branches))
        }
    }

    fn seq(&mut self) -> Result<Node, GlobError> {
        let mut nodes = Vec::new();
        while let Some(b) = self.peek() {
            if b == b'|' || b == b')' {
                break;
            }
            nodes.push(self.repeat()?);
        }
        match nodes.len() {
            0 => Ok(Node::Empty),
            1 => nodes.pop().ok_or_else(|| GlobError {
                what: "an empty sequence".to_string(),
            }),
            _ => Ok(Node::Seq(nodes)),
        }
    }

    fn repeat(&mut self) -> Result<Node, GlobError> {
        let atom = self.atom()?;
        let Some(b) = self.peek() else {
            return Ok(atom);
        };
        let (min, max) = match b {
            b'*' => (0, None),
            b'+' => (1, None),
            b'?' => (0, Some(1)),
            _ => return Ok(atom),
        };
        self.at += 1;
        Ok(Node::Repeat {
            node: Box::new(atom),
            min,
            max,
        })
    }

    fn atom(&mut self) -> Result<Node, GlobError> {
        let Some(b) = self.peek() else {
            return Ok(Node::Empty);
        };
        self.at += 1;
        match b {
            b'(' => {
                let inner = self.alt()?;
                if self.peek() != Some(b')') {
                    return Err(GlobError {
                        what: "an unterminated group".to_string(),
                    });
                }
                self.at += 1;
                Ok(inner)
            }
            b'[' => self.class(),
            b'.' => Ok(Node::Any),
            b'^' => Ok(Node::Start),
            b'$' => Ok(Node::End),
            b'\\' => {
                let Some(escaped) = self.peek() else {
                    return Err(GlobError {
                        what: "a trailing backslash".to_string(),
                    });
                };
                self.at += 1;
                Ok(Node::Byte(escaped))
            }
            other => Ok(Node::Byte(other)),
        }
    }

    fn class(&mut self) -> Result<Node, GlobError> {
        let mut negated = false;
        if self.peek() == Some(b'^') {
            negated = true;
            self.at += 1;
        }
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let Some(b) = self.peek() else {
                return Err(GlobError {
                    what: "an unterminated bracket expression".to_string(),
                });
            };
            if b == b']' && !first {
                self.at += 1;
                break;
            }
            first = false;
            // a POSIX character class: `[:name:]` inside the expression; an unknown name is a
            // pattern the shell's ERE refused, so it matches nothing here
            if b == b'[' && self.text.get(self.at + 1) == Some(&b':') {
                let start = self.at + 2;
                let mut end = start;
                while end + 1 < self.text.len()
                    && !(self.text[end] == b':' && self.text[end + 1] == b']')
                {
                    end += 1;
                }
                if end + 1 >= self.text.len() {
                    return Err(GlobError {
                        what: "an unterminated character class".to_string(),
                    });
                }
                let Some(class) = PosixClass::parse(&self.text[start..end]) else {
                    return Err(GlobError {
                        what: "an unknown character class".to_string(),
                    });
                };
                self.at = end + 2;
                items.push(ClassItem::Posix(class));
                continue;
            }
            let low = self.class_byte()?;
            if self.peek() == Some(b'-') && self.text.get(self.at + 1) != Some(&b']') {
                self.at += 1;
                let high = self.class_byte()?;
                items.push(ClassItem::Range(low, high));
            } else {
                items.push(ClassItem::Byte(low));
            }
        }
        Ok(Node::Class { negated, items })
    }

    fn class_byte(&mut self) -> Result<u8, GlobError> {
        let Some(b) = self.peek() else {
            return Err(GlobError {
                what: "an empty bracket expression".to_string(),
            });
        };
        self.at += 1;
        if b != b'\\' {
            return Ok(b);
        }
        let Some(escaped) = self.peek() else {
            return Err(GlobError {
                what: "a trailing backslash".to_string(),
            });
        };
        self.at += 1;
        Ok(escaped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_source_list_splits_at_depth_zero_and_trims() {
        assert_eq!(
            split_sources(b"lib/*.sh, lib/old.sh, bin/*"),
            vec![
                b"lib/*.sh".to_vec(),
                b"lib/old.sh".to_vec(),
                b"bin/*".to_vec()
            ]
        );
        assert_eq!(
            split_sources(b"src/{a,b}/*.ts, \"x y\""),
            vec![b"src/{a,b}/*.ts".to_vec(), b"x y".to_vec()]
        );
        assert_eq!(split_sources(b" , "), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn a_star_claims_without_crossing_a_slash_and_a_double_star_crosses() {
        assert!(source_matches(b"lib/a.sh", b"lib/*.sh"));
        assert!(!source_matches(b"lib/x/a.sh", b"lib/*.sh"));
        assert!(source_matches(b"lib/x/a.sh", b"lib/**"));
        assert!(source_matches(b"lib/a.sh", b"lib/**"));
        assert!(source_matches(b"src/a/b.ts", b"**/*.ts"));
        assert!(source_matches(b"a.ts", b"**/*.ts"));
        assert!(source_matches(b"src/a/b.ts", b"src/**/b.ts"));
        assert!(source_matches(b"src/b.ts", b"src/**/b.ts"));
    }

    #[test]
    fn a_brace_group_is_an_alternation_and_a_dot_is_literal() {
        assert!(source_matches(b"src/a.ts", b"src/{a,b}.ts"));
        assert!(source_matches(b"src/b.ts", b"src/{a,b}.ts"));
        assert!(!source_matches(b"src/c.ts", b"src/{a,b}.ts"));
        assert!(!source_matches(b"src/aXts", b"src/a.ts"));
        assert!(source_matches(b"bin/b", b"bin/[a-c]"));
        assert!(!source_matches(b"bin/d", b"bin/[a-c]"));
    }

    #[test]
    fn the_shell_regex_operators_keep_their_meaning() {
        assert!(source_matches(b"opt/ab.sh", b"opt/ab?.sh"));
        assert!(source_matches(b"opt/a.sh", b"opt/ab?.sh"));
        assert!(!source_matches(b"opt/abb.sh", b"opt/ab?.sh"));
        assert!(!source_matches(b"opt/abc.sh", b"opt/ab?.sh"));
        assert!(source_matches(b"x/aa.sh", b"x/a+.sh"));
        assert!(!source_matches(b"x/b.sh", b"x/a+.sh"));
    }

    #[test]
    fn an_exact_spelling_claims_before_any_pattern_is_read() {
        assert!(source_matches(b"a[b", b"a[b"));
        assert!(source_matches(b"a(b", b"a(b"));
        assert!(!source_matches(b"a(b", b"a(c"));
    }

    #[test]
    fn the_specificity_counts_the_literal_part_then_the_wildcards() {
        assert_eq!(source_literal(b"extensions/docs/**"), 16);
        assert_eq!(source_literal(b"extensions/**"), 11);
        assert!(source_beats(b"extensions/docs/**", b"extensions/**"));
        assert!(source_beats(b"lib/x/run.sh", b"lib/*/run.sh"));
        assert!(!source_beats(b"src/**", b"src/**"));
        assert_eq!(source_wildcards(b"**/*.ts"), 3);
    }

    #[test]
    fn the_prefix_is_the_literal_head_cut_before_a_live_metacharacter() {
        assert_eq!(source_prefix(b"src/widgets/*.cs"), b"src/widgets/".to_vec());
        assert_eq!(source_prefix(b"a|b"), Vec::<u8>::new());
        assert_eq!(source_prefix(b"ab(c*"), b"a".to_vec());
    }

    #[test]
    fn a_malformed_bracket_matches_nothing_and_names_itself() {
        assert!(!source_matches(b"a", b"[a"));
        assert!(parse(b"[a").is_err());
        assert!(parse(b"(a").is_err());
        // a mid-pattern anchor is a regular expression the shell's awk refuses (its ERE dies);
        // the port's stated policy is that any pattern the shell refuses matches nothing (the
        // exact spelling still claims first, as the shell's equality test did)
        assert!(!source_matches(b"aXb", b"a^b"));
        assert!(source_matches(b"a^b", b"a^b"));
    }

    #[test]
    fn the_bracket_family_reads_negation_ranges_and_a_literal_close() {
        assert!(source_matches(b"bin/a", b"bin/[a-c]"));
        assert!(!source_matches(b"bin/z", b"bin/[a-c]"));
        assert!(source_matches(b"bin/z", b"bin/[^a-c]"));
        assert!(source_matches(b"bin/-", b"bin/[a-]"));
        assert_eq!(to_regex(b"bin[]]"), b"^bin[]]$".to_vec());
        assert_eq!(
            parse(b"[]]"),
            Ok(Node::Class {
                negated: false,
                items: vec![ClassItem::Byte(b']')]
            })
        );
        assert!(matches_node(&parse(b"bin[]]").expect("tree"), b"bin]"));
        assert!(source_matches(b"bin]", b"bin[]]"));
        assert!(source_matches(b"bin/^", b"bin/[\\^]"));
    }

    #[test]
    fn the_posix_classes_match_the_c_locale_bytes_the_shell_matched() {
        assert!(source_matches(b"x/a", b"x/[[:alpha:]]"));
        assert!(!source_matches(b"x/1", b"x/[[:alpha:]]"));
        assert!(source_matches(b"x/1", b"x/[[:digit:]]"));
        assert!(source_matches(b"x/A1", b"x/[[:alnum:]][[:xdigit:]]"));
        assert!(source_matches(b"x/ ", b"x/[[:space:]]"));
        assert!(source_matches(b"x/ ", b"x/[[:blank:]]"));
        assert!(source_matches(b"x/!", b"x/[[:punct:]]"));
        assert!(!source_matches(b"x/a", b"x/[[:punct:]]"));
        assert!(source_matches(b"x/ab", b"x/[[:lower:]][[:lower:]]"));
        assert!(source_matches(b"x/\x07", b"x/[[:cntrl:]]"));
        assert!(source_matches(b"x/~", b"x/[[:graph:]]"));
        assert!(source_matches(b"x/ ", b"x/[[:print:]]"));
        assert!(source_matches(b"x/Z", b"x/[[:upper:]]"));
        assert!(source_matches(b"x/9", b"x/[^[:alpha:]]"));
        // the C locale's set is byte sized: a UTF-8 continuation byte is no alpha
        assert!(!source_matches(
            "x/é".as_bytes(),
            b"x/[[:alpha:]][[:alpha:]]"
        ));
    }

    #[test]
    fn an_unknown_or_unterminated_class_matches_nothing_as_the_shell_died() {
        assert!(!source_matches(b"a", b"[[:bogus:]]"));
        assert!(parse(b"[[:bogus:]]").is_err());
        assert!(!source_matches(b"a", b"[[:alpha:]"));
        assert!(parse(b"[[:alpha:]").is_err());
    }
}
