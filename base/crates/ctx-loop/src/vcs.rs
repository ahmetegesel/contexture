//! The version-control answer: the branch line today's bootstrap stores, read by git's status in
//! the folder the loop works in. The pure core asks the question in its own words and names no
//! program; this crate answers it, starting the machine's git exactly as the old bootstrap did.

use std::process::{Command, Stdio};

/// The first line of `git status -sb` in the root, `## ` dropped and the leading blanks trimmed;
/// `none` outside a repository, when git is absent, or when its answer carries no branch.
pub fn branch(root: &[u8]) -> Vec<u8> {
    let mut c = Command::new("git");
    c.args(["-C", "."])
        .args(["status", "-sb"])
        .current_dir(ctx_storage::sys::path_of(root))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    ctx_storage::entry::child(&mut c);
    match c.output() {
        Ok(o) if o.status.success() => parse(&o.stdout),
        _ => b"none".to_vec(),
    }
}

/// The branch line of a status answer, today's parse: the first line, its `## ` marker dropped,
/// its leading blanks trimmed, `none` when nothing is left.
fn parse(out: &[u8]) -> Vec<u8> {
    let first = out.split(|&c| c == b'\n').next().unwrap_or_default();
    let first = first.strip_prefix(b"##").unwrap_or(first);
    let mut a = 0;
    while a < first.len() && matches!(first[a], b' ' | b'\t') {
        a += 1;
    }
    if a == first.len() {
        b"none".to_vec()
    } else {
        first[a..].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn the_parse_reads_todays_branch_line() {
        assert_eq!(parse(b"## main\n"), b"main".to_vec());
        assert_eq!(
            parse(b"## feature/x...origin/feature/x [ahead 1]\n"),
            b"feature/x...origin/feature/x [ahead 1]".to_vec()
        );
        assert_eq!(
            parse(b"## HEAD (no branch)\n"),
            b"HEAD (no branch)".to_vec()
        );
        // a line without the marker keeps its text, the leading blanks trimmed as today
        assert_eq!(parse(b"  weird\n"), b"weird".to_vec());
        assert_eq!(parse(b""), b"none".to_vec());
        assert_eq!(parse(b"##   \t\n"), b"none".to_vec());
    }
}
