//! store.search: the exact rule over the raw stored values, delegated to the pure core engine:
//! one line of a value, ASCII case folded, a line opening with # never matching, one result per
//! entity and section with the first matching line as the snippet, results in bytewise key and
//! line order, the limit applied after the walk.

#[cfg(test)]
use ctx_core::store_rule::{pattern_admits, Engine};

use ctx_core::store_rule::{
    check_registered_mode, check_search_limit, check_search_mode, exact_search, query_from_lines,
    search_answer, SearchRefusal, SearchSchema,
};

use super::{done, q, stdin_lines, Drv, INVALID};
use crate::sys::{is_file, path_of};

fn schema_of(d: &Drv) -> SearchSchema {
    let Ok(content) = std::fs::read(path_of(&d.sd.file)) else {
        return SearchSchema::default();
    };
    let fname =
        d.sd.file
            .rsplit(|&c| c == b'/')
            .next()
            .unwrap_or(&d.sd.file);
    match crate::datafile::parse(&content, fname, &d.sd.ns, false) {
        Ok(decl) => SearchSchema::from_declaration(&decl),
        Err(_) => SearchSchema::default(),
    }
}

fn refuse_search(d: &mut Drv, r: SearchRefusal) -> ! {
    match r {
        SearchRefusal::Args => d.refuse(
            1,
            INVALID,
            b"store.search takes the namespace, the mode, and an optional limit",
        ),
        SearchRefusal::MalformedMode { mode } => {
            d.refuse(1, INVALID, &q(&[b"malformed mode '", &mode, b"'"]))
        }
        SearchRefusal::MalformedLimit { limit } => d.refuse(
            1,
            INVALID,
            &q(&[
                b"--limit takes a number, 0 for every result: '",
                &limit,
                b"'",
            ]),
        ),
        SearchRefusal::ModeNotRegistered { mode } => d.refuse(
            1,
            "ERR_CAPABILITY_UNSUPPORTED",
            &q(&[
                b"mode '",
                &mode,
                b"' is not registered; registered modes: exact",
            ]),
        ),
        SearchRefusal::DuplicateQuery => d.refuse(1, INVALID, b"duplicate payload line 'query='"),
        SearchRefusal::UnknownPayloadLine { line } => d.refuse(
            1,
            INVALID,
            &q(&[b"unknown payload line '", &line, b"' (query= only)"]),
        ),
        SearchRefusal::MissingQuery => d.refuse(1, INVALID, b"missing the query payload"),
        SearchRefusal::EmptyQuery => d.refuse(1, INVALID, b"the search query is empty"),
        SearchRefusal::SectionClash { key } => d.refuse(
            1,
            INVALID,
            &q(&[
                b"store.search: error: key '",
                &key,
                b"' matches document rules with different sections",
            ]),
        ),
    }
}

pub(crate) fn search(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.search".to_vec();
    if a.len() < 2 || a.len() > 3 {
        refuse_search(d, SearchRefusal::Args);
    }
    let (ns, mode) = (&a[0], &a[1]);
    if let Err(r) = check_search_mode(mode) {
        refuse_search(d, r);
    }
    let limit = match check_search_limit(a.get(2).map(Vec::as_slice)) {
        Ok(limit) => limit,
        Err(r) => refuse_search(d, r),
    };
    d.store_data(b"store.search", ns);
    if let Err(r) = check_registered_mode(mode, &[b"exact".as_slice()]) {
        refuse_search(d, r);
    }
    let query = match query_from_lines(&stdin_lines()) {
        Ok(query) => query,
        Err(r) => refuse_search(d, r),
    };
    d.cache_listings();
    let mut values: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for k in d.list_keys(b"", false, true) {
        let Some(p) = d.read_path(&k) else { continue };
        if is_file(&p) {
            let Ok(content) = std::fs::read(path_of(&p)) else {
                continue;
            };
            values.push((k, content));
        }
    }
    let schema = schema_of(d);
    let result = match exact_search(&schema, &values, &query, limit) {
        Ok(result) => result,
        Err(r) => refuse_search(d, r),
    };
    let o = search_answer(ns, &query, &result);
    d.answer(&o);
    d.notice();
    done()
}

#[cfg(test)]
mod tests {
    use super::{pattern_admits as pat_match, Engine};
    use std::collections::HashSet;

    fn snippet(line: &[u8]) -> Option<Vec<u8>> {
        let mut e = Engine {
            q: b"needle".to_vec(),
            seen: HashSet::new(),
            hits: Vec::new(),
        };
        e.match_line(b"k", b"body", b"document", b"k", line);
        e.hits.pop().map(|h| h.snip)
    }

    #[test]
    fn the_exact_line_rule() {
        assert_eq!(snippet(b"a NEEDLE here"), Some(b"a NEEDLE here".to_vec()));
        assert_eq!(snippet(b"# needle"), None);
        assert_eq!(snippet(b"  # needle"), Some(b"# needle".to_vec()));
        assert_eq!(
            snippet(b"  WHAT: \"  a needle  \"  "),
            Some(b"a needle".to_vec())
        );
        assert_eq!(snippet(b"OBJECTIVE:needle"), Some(b"needle".to_vec()));
        assert_eq!(snippet(b"nothing"), None);
    }

    #[test]
    fn document_patterns() {
        assert!(pat_match(b"<unit>/state", b"u1/state"));
        assert!(!pat_match(b"<unit>/state", b"u1/backlog"));
        assert!(pat_match(
            b"<unit>/lanes/<lane>/<rest...>",
            b"u1/lanes/l1/a/b"
        ));
        assert!(!pat_match(b"<unit>/lanes/<lane>/<rest...>", b"u1/lanes/l1"));
        assert!(!pat_match(b"", b"a"));
    }
}
