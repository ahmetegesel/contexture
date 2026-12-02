//! diff.awk as a stream function: the unified diff context reduction, byte for byte.

use ctx_storage::sys::{find, q};

use super::{join, lines};

const MAX_CONTEXT: usize = 1;

struct Reduce<'a> {
    seen_hunk: bool,
    pending: Vec<u8>,
    new_file: bool,
    deleted_file: bool,
    rename_from: Vec<u8>,
    rename_to: Vec<u8>,
    context: Vec<&'a [u8]>,
    out: Vec<Vec<u8>>,
    out_bytes: usize,
}

impl<'a> Reduce<'a> {
    fn emit(&mut self, line: &[u8]) {
        self.out_bytes += line.len() + 1;
        self.out.push(line.to_vec());
    }

    fn flush_header(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let line = if self.new_file {
            q(&[b"diff (new): ", &self.pending])
        } else if self.deleted_file {
            q(&[b"diff (deleted): ", &self.pending])
        } else if !self.rename_from.is_empty() && !self.rename_to.is_empty() {
            q(&[
                b"diff (rename): ",
                &self.rename_from,
                b" -> ",
                &self.rename_to,
            ])
        } else {
            q(&[b"diff: ", &self.pending])
        };
        self.emit(&line);
        self.pending.clear();
        self.new_file = false;
        self.deleted_file = false;
        self.rename_from.clear();
        self.rename_to.clear();
    }

    fn flush_context(&mut self) {
        if self.context.is_empty() {
            return;
        }
        let context = std::mem::take(&mut self.context);
        if !self.seen_hunk {
            for line in &context {
                self.emit(line);
            }
            return;
        }
        let threshold = (2 * MAX_CONTEXT) + 1;
        if context.len() <= threshold {
            for line in &context {
                self.emit(line);
            }
        } else {
            for line in context.iter().take(MAX_CONTEXT) {
                self.emit(line);
            }
            let elided = context.len() - (2 * MAX_CONTEXT);
            let notice = format!(
                "  ... ({elided} context lines collapsed; COMPACT_DISABLE=1 for the raw stream)"
            );
            self.emit(notice.as_bytes());
            for line in context.iter().skip(context.len() - MAX_CONTEXT) {
                self.emit(line);
            }
        }
    }

    fn process(&mut self, line: &'a [u8]) {
        if line.starts_with(b"diff --git ") {
            self.flush_context();
            self.flush_header();
            let mut name = line;
            if let Some(rest) = line.strip_prefix(b"diff --git a/") {
                name = rest;
            }
            if let Some(at) = find(name, b" b/") {
                name = &name[..at];
            }
            self.pending = name.to_vec();
            return;
        }
        if line.starts_with(b"new file mode ") {
            self.new_file = true;
            return;
        }
        if line.starts_with(b"deleted file mode ") {
            self.deleted_file = true;
            return;
        }
        if let Some(rest) = line.strip_prefix(b"rename from ") {
            self.rename_from = rest.to_vec();
            return;
        }
        if let Some(rest) = line.strip_prefix(b"rename to ") {
            self.rename_to = rest.to_vec();
            return;
        }
        if index_line(line) {
            return;
        }
        if line.starts_with(b"--- a/") || line.starts_with(b"--- /dev/null") {
            return;
        }
        if line.starts_with(b"+++ b/") || line.starts_with(b"+++ /dev/null") {
            self.flush_header();
            return;
        }
        if line.starts_with(b"similarity index ") {
            return;
        }
        if line.starts_with(b"@@ ") {
            if line.starts_with(b"@@ -") {
                self.seen_hunk = true;
            }
            self.flush_header();
            self.flush_context();
            self.emit(line);
            return;
        }
        if line.starts_with(b"+") || line.starts_with(b"-") {
            self.flush_header();
            self.flush_context();
            self.emit(line);
            return;
        }
        if line.starts_with(b" ") {
            self.flush_header();
            self.context.push(line);
            return;
        }
        if line.starts_with(b"\\ No newline at end of file") {
            self.flush_context();
            self.emit(line);
            return;
        }
        self.flush_header();
        self.flush_context();
        self.emit(line);
    }
}

/// `^index [0-9a-fA-F]+\.\.`: a blob line the reduction drops.
fn index_line(line: &[u8]) -> bool {
    let Some(rest) = line.strip_prefix(b"index ") else {
        return false;
    };
    let hex = rest.iter().take_while(|c| c.is_ascii_hexdigit()).count();
    hex > 0 && rest.get(hex..).is_some_and(|r| r.starts_with(b".."))
}

pub(super) fn reduce(clean: &[u8]) -> Vec<u8> {
    if clean.is_empty() {
        return Vec::new();
    }
    let raw = lines(clean);
    let raw_bytes: usize = raw.iter().map(|l| l.len() + 1).sum();
    let mut r = Reduce {
        seen_hunk: false,
        pending: Vec::new(),
        new_file: false,
        deleted_file: false,
        rename_from: Vec::new(),
        rename_to: Vec::new(),
        context: Vec::new(),
        out: Vec::new(),
        out_bytes: 0,
    };
    for line in &raw {
        r.process(line);
    }
    if !r.seen_hunk {
        return join(&raw);
    }
    r.flush_context();
    r.flush_header();
    if r.out.is_empty() || r.out_bytes > raw_bytes {
        return join(&raw);
    }
    join(&r.out)
}

#[cfg(test)]
mod tests {
    use super::reduce;

    fn text(v: &[u8]) -> String {
        String::from_utf8(v.to_vec()).unwrap()
    }

    #[test]
    fn a_stream_with_no_hunk_passes_verbatim() {
        let stream = b"not a diff\n\x1b[1mstill not";
        assert_eq!(reduce(stream), stream);
    }

    #[test]
    fn a_hunk_keeps_one_line_of_context_and_names_the_collapse() {
        let stream = b"diff --git a/a.txt b/a.txt\nindex 1111111..2222222 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1,7 +1,7 @@\n one\n two\n three\n four\n five\n-six\n+six!\n seven";
        let out = text(&reduce(stream));
        assert!(out.starts_with("diff: a.txt\n@@ -1,7 +1,7 @@\n one\n"));
        assert!(out
            .contains("  ... (3 context lines collapsed; COMPACT_DISABLE=1 for the raw stream)\n"));
        assert!(out.ends_with(" five\n-six\n+six!\n seven"));
        assert!(!out.contains("two\n") && !out.contains("three\n") && !out.contains("four\n"));
    }

    #[test]
    fn new_deleted_and_renamed_files_carry_their_labels() {
        let new = b"diff --git a/n.txt b/n.txt\nnew file mode 100644\nindex 0000000..1111111\n--- /dev/null\n+++ b/n.txt\n@@ -0,0 +1 @@\n+one";
        assert_eq!(text(&reduce(new)), "diff (new): n.txt\n@@ -0,0 +1 @@\n+one");
        let deleted = b"diff --git a/d.txt b/d.txt\ndeleted file mode 100644\nindex 1111111..0000000\n--- a/d.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-one";
        assert_eq!(
            text(&reduce(deleted)),
            "diff (deleted): d.txt\n@@ -1 +0,0 @@\n-one"
        );
        let renamed = b"diff --git a/old.txt b/new.txt\nsimilarity index 50%\nrename from old.txt\nrename to new.txt\n--- a/old.txt\n+++ b/new.txt\n@@ -1 +1 @@\n-x\n+y";
        assert_eq!(
            text(&reduce(renamed)),
            "diff (rename): old.txt -> new.txt\n@@ -1 +1 @@\n-x\n+y"
        );
    }

    #[test]
    fn a_moved_block_keeps_both_sides_and_the_no_newline_marker() {
        let stream = b"diff --git a/m b/m\n--- a/m\n+++ b/m\n@@ -1,2 +1,2 @@\n-alpha\n beta\n+alpha\n@@ -9 +9 @@\n-old\n+new\n\\ No newline at end of file";
        let out = text(&reduce(stream));
        assert!(out.contains("\n-alpha\n beta\n+alpha\n"));
        assert!(out.ends_with("\\ No newline at end of file"));
    }

    #[test]
    fn a_blank_line_and_a_very_long_line_survive() {
        let long = "x".repeat(200_000);
        let stream = format!("diff --git a/b b/b\n--- a/b\n+++ b/b\n@@ -1,3 +1,3 @@\n a\n\n \n b\n-old\n+new\n+{long}");
        let out = text(&reduce(stream.as_bytes()));
        assert!(out.contains(" a\n\n \n b\n-old\n+new\n"));
        assert!(out.ends_with(&format!("+{long}")));
    }

    #[test]
    fn a_blank_line_before_dropped_metadata_is_a_trailing_newline_the_shell_strips() {
        let stream = b"diff --git a/x.txt b/x.txt\n--- a/x.txt\n+++ b/x.txt\n@@ -1 +1 @@\n-a\n+b\n\nindex 1111111..2222222 100644\nsimilarity index 50%\n+++ b/x.txt";
        assert_eq!(reduce(stream), b"diff: x.txt\n@@ -1 +1 @@\n-a\n+b");
    }

    #[test]
    fn a_prefix_that_is_not_a_header_is_content() {
        let stream =
            b"diff --git a/p b/p\n--- a/p\n+++ b/p\n@@ -1 +1 @@\n+++not a header\n---not a header";
        let out = text(&reduce(stream));
        assert!(out.ends_with("+++not a header\n---not a header"));
    }
}
