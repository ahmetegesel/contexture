//! The run engine's pattern matcher: a filter's '# command:' and '# match:' directive as the
//! POSIX extended regular expression the system awk reads from a string (`$0 ~ ENVIRON[...]`),
//! over bytes, in the subset that awk takes: characters and escapes (\t \n \f \r \b \v \a \\,
//! \ddd octal, \x hex, any other escaped character itself), the dot, bracket expressions with
//! ranges, negation, escapes, and the C locale's classes, ^ where a piece may start, $, groups,
//! alternation, and the *, +, ?, and {n}, {n,}, {n,m} quantifiers. A pattern awk refuses is
//! refused here (it matches nothing), and () matches nothing as in awk. A match is a search: the
//! pattern matches anywhere in the line unless anchored. As in awk, the line reads as a start
//! mark, its bytes, and an end mark: ^ takes the start mark and $ the end mark, each once, the dot
//! and a negated bracket expression neither, so a second ^ or a piece after a $ never matches.

type Set = [u64; 4];

#[derive(Clone)]
enum Ast {
    Empty,
    Set(Set),
    Bol,
    Eol,
    Cat(Vec<Ast>),
    Alt(Box<Ast>, Box<Ast>),
    Star(Box<Ast>),
    Plus(Box<Ast>),
    Quest(Box<Ast>),
    Rep(Box<Ast>, u32, Option<u32>),
}

/// The repetition bound: a larger count refuses, so a pattern never builds an unbounded program.
const MAX_REP: u32 = 255;
const MAX_PROGRAM: usize = 1 << 16;

fn set_of(bytes: impl IntoIterator<Item = u8>) -> Set {
    let mut s = [0u64; 4];
    for b in bytes {
        s[(b >> 6) as usize] |= 1 << (b & 63);
    }
    s
}

fn has(s: &Set, b: u8) -> bool {
    s[(b >> 6) as usize] & (1 << (b & 63)) != 0
}

/// A class name's members in the C locale, the bytes 1 to 255 its test takes (awk enumerates a
/// class from 1).
fn class(name: &[u8]) -> Option<Vec<u8>> {
    let test: fn(u8) -> bool = match name {
        b"alnum" => |c| c.is_ascii_alphanumeric(),
        b"alpha" => |c| c.is_ascii_alphabetic(),
        b"blank" => |c| c == b' ' || c == b'\t',
        b"cntrl" => |c| c < 32 || c == 127,
        b"digit" => |c| c.is_ascii_digit(),
        b"graph" => |c| c.is_ascii_graphic(),
        b"lower" => |c| c.is_ascii_lowercase(),
        b"print" => |c| c == b' ' || c.is_ascii_graphic(),
        b"punct" => |c| c.is_ascii_punctuation(),
        b"space" => |c| matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'),
        b"upper" => |c| c.is_ascii_uppercase(),
        b"xdigit" => |c| c.is_ascii_hexdigit(),
        _ => return None,
    };
    Some((1..=255u8).filter(|&c| test(c)).collect())
}

struct Parser<'a> {
    p: &'a [u8],
    i: usize,
}

enum Tok {
    End,
    Or,
    Star,
    Plus,
    Quest,
    Rep(u32, Option<u32>),
    Dot,
    Hat,
    Dollar,
    Open,
    Close,
    Char(u8),
    Class(Set),
}

/// The character after a backslash, as awk's quoted() reads it.
fn quoted(p: &[u8], i: &mut usize) -> u8 {
    let Some(&c) = p.get(*i) else { return 0 };
    *i += 1;
    match c {
        b't' => b'\t',
        b'n' => b'\n',
        b'f' => 0x0c,
        b'r' => b'\r',
        b'b' => 0x08,
        b'v' => 0x0b,
        b'a' => 0x07,
        b'x' => {
            let mut v: u32 = 0;
            let mut n = 0;
            while n < 2 {
                let Some(d) = p.get(*i).and_then(|c| (*c as char).to_digit(16)) else { break };
                v = v * 16 + d;
                *i += 1;
                n += 1;
            }
            v as u8
        }
        b'0'..=b'7' => {
            let mut v = (c - b'0') as u32;
            for _ in 0..2 {
                match p.get(*i) {
                    Some(d @ b'0'..=b'7') => {
                        v = v * 8 + (d - b'0') as u32;
                        *i += 1;
                    }
                    _ => break,
                }
            }
            v as u8
        }
        _ => c,
    }
}

impl Parser<'_> {
    /// One bracket expression after its '[': the first character (after a '^') taken as itself,
    /// a class name expanded in place, then escapes and ranges over the expanded run.
    fn bracket(&mut self) -> Option<Set> {
        let p = self.p;
        let negate = p.get(self.i) == Some(&b'^');
        if negate {
            self.i += 1;
        }
        // the raw run: (byte, escaped) pairs
        let mut run: Vec<(u8, bool)> = Vec::new();
        let start = self.i;
        loop {
            let c = *p.get(self.i)?;
            self.i += 1;
            if c == b'\\' {
                p.get(self.i)?;
                let v = quoted(p, &mut self.i);
                run.push((v, true));
            } else if c == b'[' && p.get(self.i) == Some(&b':') {
                let rest = &p[self.i + 1..];
                let end = rest.iter().position(|&x| x == b':');
                match end.filter(|&e| rest.get(e + 1) == Some(&b']')).and_then(|e| class(&rest[..e]).map(|m| (e, m))) {
                    Some((e, members)) => {
                        self.i += e + 3;
                        run.extend(members.into_iter().map(|m| (m, false)));
                    }
                    None => run.push((c, false)),
                }
            } else if self.i - 1 == start {
                run.push((c, false));
            } else if c == b']' {
                break;
            } else {
                run.push((c, false));
            }
        }
        let mut out: Vec<u8> = Vec::new();
        let mut k = 0;
        while k < run.len() {
            let (c, esc) = run[k];
            k += 1;
            if c == b'-' && !esc && !out.is_empty() && out.last() != Some(&0) && k < run.len() {
                let lo = out[out.len() - 1];
                let (hi, _) = run[k];
                k += 1;
                if lo > hi {
                    out.pop();
                    continue;
                }
                out.extend(lo.saturating_add(1)..=hi);
                continue;
            }
            out.push(c);
        }
        let s = set_of(out);
        Some(if negate { [!s[0], !s[1], !s[2], !s[3]] } else { s })
    }

    /// '{' after a digit: {n}, {n,}, or {n,m}; any other shape refuses (None); '{' before no
    /// digit is a character.
    fn rep(&mut self) -> Option<Result<Tok, ()>> {
        let p = self.p;
        if !p.get(self.i).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        let (mut num, mut n, mut digits, mut comma) = (0u64, 0u64, false, false);
        loop {
            let Some(&c) = p.get(self.i) else { return Some(Err(())) };
            self.i += 1;
            match c {
                b'}' => break,
                b'0'..=b'9' => {
                    num = (num * 10 + (c - b'0') as u64).min(u64::from(u32::MAX));
                    digits = true;
                }
                b',' if !comma => {
                    comma = true;
                    n = num;
                    num = 0;
                    digits = false;
                }
                _ => return Some(Err(())),
            }
        }
        let (lo, hi) = match (comma, digits) {
            (true, true) if num < n => return Some(Err(())),
            (true, true) => (n, Some(num)),
            (true, false) => (n, None),
            (false, true) => (num, Some(num)),
            (false, false) => return Some(Err(())),
        };
        if lo > MAX_REP as u64 || hi.is_some_and(|h| h > MAX_REP as u64) {
            return Some(Err(()));
        }
        Some(Ok(Tok::Rep(lo as u32, hi.map(|h| h as u32))))
    }

    fn next(&mut self) -> Result<Tok, ()> {
        let Some(&c) = self.p.get(self.i) else { return Ok(Tok::End) };
        self.i += 1;
        Ok(match c {
            b'|' => Tok::Or,
            b'*' => Tok::Star,
            b'+' => Tok::Plus,
            b'?' => Tok::Quest,
            b'.' => Tok::Dot,
            b'^' => Tok::Hat,
            b'$' => Tok::Dollar,
            b'(' => Tok::Open,
            b')' => Tok::Close,
            b'\\' => Tok::Char(quoted(self.p, &mut self.i)),
            b'[' => Tok::Class(self.bracket().ok_or(())?),
            b'{' => match self.rep() {
                Some(r) => r?,
                None => Tok::Char(b'{'),
            },
            _ => Tok::Char(c),
        })
    }
}

struct Grammar<'a> {
    lex: Parser<'a>,
    tok: Tok,
}

impl Grammar<'_> {
    fn advance(&mut self) -> Result<(), ()> {
        self.tok = self.lex.next()?;
        Ok(())
    }

    fn regexp(&mut self) -> Result<Ast, ()> {
        let mut a = self.concat()?;
        while matches!(self.tok, Tok::Or) {
            self.advance()?;
            let b = self.concat()?;
            a = Ast::Alt(Box::new(a), Box::new(b));
        }
        Ok(a)
    }

    /// A primary, then the atoms a concatenation takes (never a ^ after the first).
    fn concat(&mut self) -> Result<Ast, ()> {
        let mut v = vec![self.primary()?];
        while matches!(self.tok, Tok::Char(_) | Tok::Dot | Tok::Class(_) | Tok::Dollar | Tok::Open) {
            v.push(self.primary()?);
        }
        Ok(if v.len() == 1 { v.pop().unwrap_or(Ast::Empty) } else { Ast::Cat(v) })
    }

    fn primary(&mut self) -> Result<Ast, ()> {
        let atom = match std::mem::replace(&mut self.tok, Tok::End) {
            Tok::Char(c) => {
                self.advance()?;
                Ast::Set(set_of([c]))
            }
            Tok::Dot => {
                self.advance()?;
                Ast::Set([!0, !0, !0, !0])
            }
            Tok::Class(s) => {
                self.advance()?;
                Ast::Set(s)
            }
            Tok::Hat => {
                self.advance()?;
                Ast::Bol
            }
            Tok::Dollar => {
                self.advance()?;
                Ast::Eol
            }
            Tok::Open => {
                self.advance()?;
                if matches!(self.tok, Tok::Close) {
                    self.advance()?;
                    Ast::Set([0; 4])
                } else {
                    let inner = self.regexp()?;
                    if !matches!(self.tok, Tok::Close) {
                        return Err(());
                    }
                    self.advance()?;
                    inner
                }
            }
            _ => return Err(()),
        };
        self.unary(atom)
    }

    fn unary(&mut self, mut a: Ast) -> Result<Ast, ()> {
        loop {
            a = match self.tok {
                Tok::Star => Ast::Star(Box::new(a)),
                Tok::Plus => Ast::Plus(Box::new(a)),
                Tok::Quest => Ast::Quest(Box::new(a)),
                Tok::Rep(lo, hi) => Ast::Rep(Box::new(a), lo, hi),
                _ => return Ok(a),
            };
            self.advance()?;
        }
    }
}

#[derive(Clone, Copy)]
enum Inst {
    Byte(usize),
    Start,
    End,
    Split(usize, usize),
    Jmp(usize),
    Match,
}

/// One symbol of a line as awk's matcher reads it.
#[derive(Clone, Copy)]
enum Sym {
    Start,
    Byte(u8),
    End,
}

/// A compiled pattern: its program over byte sets.
pub struct Ere {
    prog: Vec<Inst>,
    sets: Vec<Set>,
}

struct Compiler {
    prog: Vec<Inst>,
    sets: Vec<Set>,
}

impl Compiler {
    fn emit(&mut self, i: Inst) -> Result<usize, ()> {
        if self.prog.len() >= MAX_PROGRAM {
            return Err(());
        }
        self.prog.push(i);
        Ok(self.prog.len() - 1)
    }

    fn patch(&mut self, at: usize, i: Inst) {
        self.prog[at] = i;
    }

    fn compile(&mut self, a: &Ast) -> Result<(), ()> {
        match a {
            Ast::Empty => {}
            Ast::Set(s) => {
                self.sets.push(*s);
                self.emit(Inst::Byte(self.sets.len() - 1))?;
            }
            Ast::Bol => {
                self.emit(Inst::Start)?;
            }
            Ast::Eol => {
                self.emit(Inst::End)?;
            }
            Ast::Cat(v) => {
                for x in v {
                    self.compile(x)?;
                }
            }
            Ast::Alt(x, y) => {
                let split = self.emit(Inst::Split(0, 0))?;
                self.compile(x)?;
                let jmp = self.emit(Inst::Jmp(0))?;
                let second = self.prog.len();
                self.compile(y)?;
                let end = self.prog.len();
                self.patch(split, Inst::Split(split + 1, second));
                self.patch(jmp, Inst::Jmp(end));
            }
            Ast::Star(x) => {
                let split = self.emit(Inst::Split(0, 0))?;
                self.compile(x)?;
                self.emit(Inst::Jmp(split))?;
                let end = self.prog.len();
                self.patch(split, Inst::Split(split + 1, end));
            }
            Ast::Plus(x) => {
                let start = self.prog.len();
                self.compile(x)?;
                let split = self.emit(Inst::Split(0, 0))?;
                self.patch(split, Inst::Split(start, split + 1));
            }
            Ast::Quest(x) => {
                let split = self.emit(Inst::Split(0, 0))?;
                self.compile(x)?;
                let end = self.prog.len();
                self.patch(split, Inst::Split(split + 1, end));
            }
            Ast::Rep(x, lo, hi) => {
                for _ in 0..*lo {
                    self.compile(x)?;
                }
                match hi {
                    None => self.compile(&Ast::Star(x.clone()))?,
                    Some(h) => {
                        for _ in *lo..*h {
                            self.compile(&Ast::Quest(x.clone()))?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

impl Ere {
    /// The pattern compiled, or none when awk would refuse it.
    pub fn new(pattern: &[u8]) -> Option<Ere> {
        let ast = if pattern.is_empty() {
            Ast::Empty
        } else {
            let mut g = Grammar { lex: Parser { p: pattern, i: 0 }, tok: Tok::End };
            g.advance().ok()?;
            let a = g.regexp().ok()?;
            if !matches!(g.tok, Tok::End) {
                return None;
            }
            a
        };
        let mut c = Compiler { prog: Vec::new(), sets: Vec::new() };
        c.compile(&ast).ok()?;
        c.emit(Inst::Match).ok()?;
        Some(Ere { prog: c.prog, sets: c.sets })
    }

    /// Whether the pattern matches anywhere in the line: a thread starts before every symbol but
    /// the end mark is a start too (awk's leading .* takes the start mark and every byte), and a
    /// thread reaching the end of the program matches.
    pub fn is_match(&self, line: &[u8]) -> bool {
        let n = self.prog.len();
        let syms = line.len() + 2;
        let sym = |k: usize| match k {
            0 => Sym::Start,
            k if k <= line.len() => Sym::Byte(line[k - 1]),
            _ => Sym::End,
        };
        let mut cur: Vec<usize> = Vec::with_capacity(n);
        let mut next: Vec<usize> = Vec::with_capacity(n);
        let mut seen = vec![usize::MAX; n];
        let mut stack: Vec<usize> = Vec::new();
        for pos in 0..=syms {
            if pos < syms && self.add(0, pos, &mut cur, &mut seen, &mut stack) {
                return true;
            }
            if pos == syms {
                break;
            }
            let s = sym(pos);
            next.clear();
            for &pc in &cur {
                let takes = match (self.prog[pc], s) {
                    (Inst::Byte(set), Sym::Byte(b)) => has(&self.sets[set], b),
                    (Inst::Start, Sym::Start) | (Inst::End, Sym::End) => true,
                    _ => false,
                };
                if takes && self.add(pc + 1, pos + 1, &mut next, &mut seen, &mut stack) {
                    return true;
                }
            }
            std::mem::swap(&mut cur, &mut next);
        }
        false
    }

    /// The epsilon closure of pc at the position into the list: true when it reaches Match.
    fn add(&self, pc: usize, pos: usize, list: &mut Vec<usize>, seen: &mut [usize], stack: &mut Vec<usize>) -> bool {
        stack.push(pc);
        while let Some(pc) = stack.pop() {
            if seen[pc] == pos {
                continue;
            }
            seen[pc] = pos;
            match self.prog[pc] {
                Inst::Match => {
                    stack.clear();
                    return true;
                }
                Inst::Byte(_) | Inst::Start | Inst::End => list.push(pc),
                Inst::Jmp(t) => stack.push(t),
                Inst::Split(a, b) => {
                    stack.push(b);
                    stack.push(a);
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::Ere;

    fn m(p: &str, s: &str) -> bool {
        Ere::new(p.as_bytes()).is_some_and(|e| e.is_match(s.as_bytes()))
    }

    #[test]
    fn the_shipped_shapes_match_as_awk_reads_them() {
        assert!(m("^git (diff|show)( |$)", "git diff HEAD"));
        assert!(m("^git (diff|show)( |$)", "git show"));
        assert!(!m("^git (diff|show)( |$)", "git showx"));
        assert!(m("^(total [0-9]+|[-dcbpls][-rwxStTsST]{9}[@+]?[ \\t]+[0-9]+)", "drwxr-xr-x@ 5 me"));
        assert!(m("^(total [0-9]+|[-dcbpls][-rwxStTsST]{9}[@+]?[ \\t]+[0-9]+)", "-rw-r--r--\t1 x"));
        assert!(!m("^(total [0-9]+|[-dcbpls][-rwxStTsST]{9}[@+]?[ \\t]+[0-9]+)", "-rw-r--r 1 x"));
        assert!(m("(:[0-9]+:[0-9]+: (fatal )?error:|^error)", "a.c:1:2: error: x"));
        assert!(m("(:[0-9]+:[0-9]+: (fatal )?error:|^error)", "error[E0308]"));
        assert!(!m("(:[0-9]+:[0-9]+: (fatal )?error:|^error)", "an error"));
        assert!(m("^[ \\t]*(✓|❯|×)", "  ✓ ok"));
        assert!(m("[(][0-9]+,[0-9]+[)]: (error|warning) TS[0-9]+:", "a.ts(1,2): error TS2322: x"));
        assert!(m("^(python3? -m )?pytest( |$)", "python -m pytest -q"));
    }

    #[test]
    fn edges_follow_awk() {
        assert!(m("", "anything"));
        assert!(!m("a()b", "ab"));
        assert!(Ere::new(b"*a").is_none());
        assert!(Ere::new(b"a|").is_none());
        assert!(Ere::new(b"a^b").is_none());
        assert!(Ere::new(b"(a").is_none());
        assert!(Ere::new(b"a)").is_none());
        assert!(Ere::new(b"a{2").is_none());
        assert!(Ere::new(b"a{3,2}").is_none());
        assert!(m("a{,2}", "a{,2}"));
        assert!(m("a{2}", "xaa"));
        assert!(!m("^a{2}$", "aaa"));
        assert!(m("^a{1,2}$", "aa"));
        assert!(m("[]a]", "]"));
        assert!(m("[^]a]", "b"));
        assert!(!m("[^]a]", "]"));
        assert!(m("[a-]", "-"));
        assert!(!m("[z-a]", "z"));
        assert!(m("\\.", "."));
        assert!(!m("\\.", "x"));
        assert!(m("x$", "abx"));
        assert!(!m("x$y", "x$y"));
        assert!(!m("(a$)$", "a"));
        assert!(m("(a$|b)c*", "a"));
        assert!(!m("^(^a)", "a"));
        assert!(!m("(^a|b)", "ca") && m("(^a|b)", "ab") && m("(^a|b)", "cb"));
        assert!(m("^$", "") && !m("^$", "x"));
        assert!(!m("[^a]", "") && !m(".", ""));
        assert!(m("[[:digit:]]+", "a1"));
        assert!(m("\\t", "\t"));
        assert!(m("\\101", "A"));
    }
}
