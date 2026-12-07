//! One long-flag reader for every command line in the three crates: a `--name` or a
//! `--name=value` token split once, checked against the flags the verb declares, and a word or
//! a short flag passed through. The parser refuses an undeclared name, a value on a flag that
//! takes none, and a missing value on one that takes one, naming the token whole so the verb
//! keeps its own refusal line byte for byte.

/// One flag a verb accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flag {
    pub name: &'static [u8],
    /// The flag takes `--name=value`; a flag without it takes the bare form alone.
    pub value: bool,
}

/// A flag taking no value: `--json`.
pub const fn word(name: &'static [u8]) -> Flag {
    Flag { name, value: false }
}

/// A flag taking a value: `--limit=N`, the empty value included (the verb decides).
pub const fn value(name: &'static [u8]) -> Flag {
    Flag { name, value: true }
}

/// One argument of the command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item<'a> {
    /// A declared long flag, the token whole, its name without `--`, and its value after `=`
    /// when one was given.
    Flag {
        raw: &'a [u8],
        name: &'a [u8],
        value: Option<&'a [u8]>,
    },
    /// A token with no leading dash.
    Word(&'a [u8]),
    /// A token with one dash: `-h`, `-l`, the verb's own short form.
    Short(&'a [u8]),
}

/// Reads a verb's arguments against the flags it declared.
pub struct Reader<'a> {
    flags: &'a [Flag],
    args: &'a [Vec<u8>],
    at: usize,
}

impl<'a> Reader<'a> {
    /// The reader over one verb's declared flags and its arguments, at the first token.
    pub fn new(flags: &'a [Flag], args: &'a [Vec<u8>]) -> Reader<'a> {
        Reader { flags, args, at: 0 }
    }

    /// The next item, or `Err` with the token whole when it is not a form the verb declared.
    ///
    /// # Errors
    ///
    /// Returns the offending token's bytes when it matches none of the verb's declared flags
    /// or takes a value it did not declare.
    pub fn next_item(&mut self) -> Option<Result<Item<'a>, &'a [u8]>> {
        let raw = self.args.get(self.at)?.as_slice();
        self.at += 1;
        Some(match classify(raw) {
            Kind::Word(w) => Ok(Item::Word(w)),
            Kind::Short(s) => Ok(Item::Short(s)),
            Kind::Flag { name, value } => {
                let allowed = self
                    .flags
                    .iter()
                    .filter(|f| f.name == name)
                    .any(|f| f.value == value.is_some());
                if !allowed {
                    return Some(Err(raw));
                }
                Ok(Item::Flag { raw, name, value })
            }
        })
    }

    /// The next raw token, unchecked: a short alias that consumes the next argument as its
    /// value takes it whole, as the shell form did.
    pub fn raw(&mut self) -> Option<&'a [u8]> {
        let raw = self.args.get(self.at)?.as_slice();
        self.at += 1;
        Some(raw)
    }
}

/// A flag token again, for a verb's diagnostic arm: `--name` or `--name=value`.
pub fn render(name: &[u8], value: Option<&[u8]>) -> Vec<u8> {
    let mut o = b"--".to_vec();
    o.extend_from_slice(name);
    if let Some(v) = value {
        o.push(b'=');
        o.extend_from_slice(v);
    }
    o
}

/// One token's shape, for a verb whose flag grammar is dynamic (a write form, a duplicate
/// form) and reads the split itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind<'a> {
    Flag {
        name: &'a [u8],
        value: Option<&'a [u8]>,
    },
    Short(&'a [u8]),
    Word(&'a [u8]),
}

/// Split one argument: `--name` and `--name=value` at the first `=`, a one-dash token, a word.
pub fn classify(raw: &[u8]) -> Kind<'_> {
    if let Some(rest) = raw.strip_prefix(b"--") {
        let (name, value) = match rest.iter().position(|&c| c == b'=') {
            Some(i) => (&rest[..i], Some(&rest[i + 1..])),
            None => (rest, None),
        };
        return Kind::Flag { name, value };
    }
    if raw.starts_with(b"-") {
        return Kind::Short(raw);
    }
    Kind::Word(raw)
}

#[cfg(test)]
mod tests {
    use super::{value, word, Flag, Item, Reader};

    fn args(items: &[&str]) -> Vec<Vec<u8>> {
        items.iter().map(|s| s.as_bytes().to_vec()).collect()
    }

    #[test]
    fn a_declared_flag_its_value_and_a_word_read_apart() {
        const FLAGS: &[Flag] = &[word(b"json"), value(b"limit")];
        let a = args(&["--json", "--limit=20", "--limit=", "query", "-h", "--other"]);
        let mut r = Reader::new(FLAGS, &a);
        assert_eq!(
            r.next_item(),
            Some(Ok(Item::Flag {
                raw: b"--json",
                name: b"json",
                value: None
            }))
        );
        assert_eq!(
            r.next_item(),
            Some(Ok(Item::Flag {
                raw: b"--limit=20",
                name: b"limit",
                value: Some(b"20")
            }))
        );
        assert_eq!(
            r.next_item(),
            Some(Ok(Item::Flag {
                raw: b"--limit=",
                name: b"limit",
                value: Some(b"")
            }))
        );
        assert_eq!(r.next_item(), Some(Ok(Item::Word(b"query"))));
        assert_eq!(r.next_item(), Some(Ok(Item::Short(b"-h"))));
        assert_eq!(r.next_item(), Some(Err(b"--other".as_slice())));
    }

    #[test]
    fn a_wrong_value_form_names_the_token_whole() {
        const FLAGS: &[Flag] = &[word(b"json"), value(b"limit")];
        let a = args(&["--json=1", "--limit", "--", "-x"]);
        let mut r = Reader::new(FLAGS, &a);
        assert_eq!(r.next_item(), Some(Err(b"--json=1".as_slice())));
        assert_eq!(r.next_item(), Some(Err(b"--limit".as_slice())));
        assert_eq!(r.next_item(), Some(Err(b"--".as_slice())));
        assert_eq!(r.next_item(), Some(Ok(Item::Short(b"-x"))));
    }
}
