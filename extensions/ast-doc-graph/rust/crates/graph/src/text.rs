//! The search text model: the two tokenizations the shell's FTS5 indexes used,
//! ported as in-process scans.
//!
//! The docs side was indexed with FTS5's `unicode61` tokenizer: a token is a
//! run of Unicode letters, numbers or private-use characters, case-folded with
//! Latin diacritics removed. The symbols side was indexed with the `trigram`
//! tokenizer: a phrase matches when its characters appear anywhere in a
//! column, case-folded, and the trigram tokenizer's default keeps diacritics
//! (`remove_diacritics 0`), so `Café` never matches the query `cafe`. Both
//! scans reproduce those match sets and the BM25 ranks the shell displayed, so
//! the query answers survive the loss of SQLite.

/// One unicode61 token: the folded text and its byte span in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// A phrase: folded terms that must appear consecutively in one column. The
/// last term may be a prefix, as a trailing `*` in an FTS5 query made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase {
    pub terms: Vec<String>,
    pub prefix_last: bool,
}

/// True for a unicode61 token character: letters, numbers and private use.
pub fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || is_private_use(c)
}

fn is_private_use(c: char) -> bool {
    matches!(c as u32,
        0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD)
}

/// The unicode61 tokenizer: contiguous runs of token characters, folded.
pub fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut run: Option<(usize, String)> = None;
    for (offset, c) in text.char_indices() {
        if is_token_char(c) {
            match &mut run {
                Some((_, folded)) => push_folded(folded, c),
                None => {
                    let mut folded = String::new();
                    push_folded(&mut folded, c);
                    run = Some((offset, folded));
                }
            }
        } else if let Some((start, folded)) = run.take() {
            tokens.push(Token {
                text: folded,
                start,
                end: offset,
            });
        }
    }
    if let Some((start, folded)) = run {
        tokens.push(Token {
            text: folded,
            start,
            end: text.len(),
        });
    }
    tokens
}

/// Fold one string the way unicode61 folds a token: lower case, Latin
/// diacritics removed, combining marks dropped.
pub fn fold(text: &str) -> String {
    let mut folded = String::new();
    for c in text.chars() {
        push_folded(&mut folded, c);
    }
    folded
}

/// Fold one string the way the trigram tokenizer folds text: case only. The
/// default trigram tokenizer removes no diacritics, so a precomposed letter
/// and its unaccented spelling stay different characters.
pub fn fold_case(text: &str) -> String {
    let mut folded = String::new();
    for c in text.chars() {
        for lower in c.to_lowercase() {
            folded.push(lower);
        }
    }
    folded
}

fn push_folded(out: &mut String, c: char) {
    if matches!(c as u32, 0x0300..=0x036F) {
        return;
    }
    let base = deaccent(c);
    for lower in base.to_lowercase() {
        out.push(lower);
    }
}

/// The Latin diacritic fold FTS5's unicode61 performs by default.
fn deaccent(c: char) -> char {
    match c {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'ā' | 'Ă' | 'ă' | 'Ą' | 'ą' | 'à' | 'á' | 'â'
        | 'ã' | 'ä' | 'å' => 'a',
        'Ç' | 'ç' | 'Ć' | 'ć' | 'Ĉ' | 'ĉ' | 'Ċ' | 'ċ' | 'Č' | 'č' => 'c',
        'Ď' | 'ď' | 'Đ' | 'đ' => 'd',
        'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'ē' | 'Ĕ' | 'ĕ' | 'Ė' | 'ė' | 'Ę' | 'ę' | 'Ě' | 'ě' | 'è'
        | 'é' | 'ê' | 'ë' => 'e',
        'Ĝ' | 'ĝ' | 'Ğ' | 'ğ' | 'Ġ' | 'ġ' | 'Ģ' | 'ģ' => 'g',
        'Ĥ' | 'ĥ' | 'Ħ' | 'ħ' => 'h',
        'Ì' | 'Í' | 'Î' | 'Ï' | 'Ĩ' | 'ĩ' | 'Ī' | 'ī' | 'Ĭ' | 'ĭ' | 'Į' | 'į' | 'İ' | 'ı' | 'ì'
        | 'í' | 'î' | 'ï' => 'i',
        'Ĵ' | 'ĵ' => 'j',
        'Ķ' | 'ķ' => 'k',
        'Ĺ' | 'ĺ' | 'Ļ' | 'ļ' | 'Ľ' | 'ľ' | 'Ŀ' | 'ŀ' | 'Ł' | 'ł' => 'l',
        'Ñ' | 'ñ' | 'Ń' | 'ń' | 'Ņ' | 'ņ' | 'Ň' | 'ň' | 'Ŋ' | 'ŋ' => 'n',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' | 'ō' | 'Ŏ' | 'ŏ' | 'Ő' | 'ő' | 'ò' | 'ó' | 'ô'
        | 'õ' | 'ö' | 'ø' => 'o',
        'Ŕ' | 'ŕ' | 'Ŗ' | 'ŗ' | 'Ř' | 'ř' => 'r',
        'Ś' | 'ś' | 'Ŝ' | 'ŝ' | 'Ş' | 'ş' | 'Š' | 'š' => 's',
        'Ţ' | 'ţ' | 'Ť' | 'ť' | 'Ŧ' | 'ŧ' => 't',
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ũ' | 'ũ' | 'Ū' | 'ū' | 'Ŭ' | 'ŭ' | 'Ů' | 'ů' | 'Ű' | 'ű' | 'Ų'
        | 'ų' | 'ù' | 'ú' | 'û' | 'ü' => 'u',
        'Ŵ' | 'ŵ' => 'w',
        'Ý' | 'ý' | 'Ÿ' | 'ÿ' | 'Ŷ' | 'ŷ' => 'y',
        'Ź' | 'ź' | 'Ż' | 'ż' | 'Ž' | 'ž' => 'z',
        other => other,
    }
}

/// Every start where `phrase` matches the token list, overlapping occurrences
/// included, as FTS5's phrase iterator enumerated them.
pub fn phrase_starts(tokens: &[Token], phrase: &Phrase) -> Vec<usize> {
    if phrase.terms.is_empty() || tokens.is_empty() {
        return Vec::new();
    }
    let last = phrase.terms.len() - 1;
    let mut starts = Vec::new();
    if tokens.len() < phrase.terms.len() {
        return starts;
    }
    for start in 0..=tokens.len() - phrase.terms.len() {
        let matched = phrase.terms.iter().enumerate().all(|(offset, term)| {
            let token = &tokens[start + offset].text;
            if offset == last && phrase.prefix_last {
                token.starts_with(term.as_str())
            } else {
                token == term
            }
        });
        if matched {
            starts.push(start);
        }
    }
    starts
}

/// The number of overlapping occurrences of a phrase in one token list.
pub fn phrase_count(tokens: &[Token], phrase: &Phrase) -> usize {
    phrase_starts(tokens, phrase).len()
}

/// The number of overlapping occurrences of `term` as a substring of each
/// case-folded column, the trigram scan's phrase frequency.
pub fn substring_hits(columns: &[&str], term: &str) -> usize {
    let needle = fold_case(term);
    let chars = needle.chars().collect::<Vec<_>>();
    if chars.len() < 3 {
        return 0;
    }
    let mut hits = 0;
    for column in columns {
        let folded = fold_case(column);
        let hay = folded.chars().collect::<Vec<_>>();
        if hay.len() < chars.len() {
            continue;
        }
        for start in 0..=hay.len() - chars.len() {
            if hay[start..start + chars.len()] == chars[..] {
                hits += 1;
            }
        }
    }
    hits
}

/// The trigram document length of one column: one token per character triple.
pub fn trigram_len(column: &str) -> usize {
    fold_case(column).chars().count().saturating_sub(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode61_tokens_split_on_punctuation_and_underscore_and_fold() {
        let tokens = tokenize("A cart_is priced, CAT!");
        let words = tokens
            .iter()
            .map(|token| token.text.as_str())
            .collect::<Vec<_>>();
        assert_eq!(words, vec!["a", "cart", "is", "priced", "cat"]);
        assert_eq!((tokens[1].start, tokens[1].end), (2, 6));
    }

    #[test]
    fn unicode61_folds_diacritics() {
        assert_eq!(fold("Café RÉSUMÉ"), "cafe resume");
    }

    #[test]
    fn a_prefix_phrase_matches_only_the_last_token_as_a_prefix() {
        let tokens = tokenize("alpha beta gamma");
        let phrase = Phrase {
            terms: vec!["alpha".to_string(), "bet".to_string()],
            prefix_last: true,
        };
        assert_eq!(phrase_starts(&tokens, &phrase), vec![0]);
        let phrase = Phrase {
            terms: vec!["alp".to_string(), "beta".to_string()],
            prefix_last: true,
        };
        assert!(phrase_starts(&tokens, &phrase).is_empty());
    }

    #[test]
    fn substrings_count_overlapping_occurrences_and_need_three_characters() {
        assert_eq!(substring_hits(&["aaaa", "xx"], "aaa"), 2);
        // The trigram tokenizer folds case but keeps diacritics.
        assert_eq!(substring_hits(&["Café"], "cafe"), 0);
        assert_eq!(substring_hits(&["Café"], "CAFÉ"), 1);
        assert_eq!(substring_hits(&["ab"], "ab"), 0);
    }

    #[test]
    fn trigram_lengths_count_characters_minus_two() {
        assert_eq!(trigram_len("cart"), 2);
        assert_eq!(trigram_len("ab"), 0);
        assert_eq!(trigram_len("café"), 2);
    }
}
