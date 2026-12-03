//! The declaration preview: what an extension declares, read from its own manifest and its
//! module parts' manifests without running any extension code, and the changed set against an
//! installed copy. The sections are the source's whole surface: commands, hooked events,
//! filtered commands, needs, binaries, and containers. A container line lists its name and its
//! declaration file; the old copy's containers are shown without a comparison, and the update
//! preview's comparison and ctx store check are phase B.

use ctx_storage::sys::{is_file, q};

use super::manifest::parse as extension_manifest;
use crate::discovery::manifest as module_manifest;

/// One extension's declarations as the preview reads them, each row already the line the
/// preview prints: a command as '<module>: <name>', a hook as '<module>: <point>[ block]'.
#[derive(Default, Clone)]
pub(crate) struct Decls {
    pub commands: Vec<Vec<u8>>,
    pub hooks: Vec<Vec<u8>>,
    pub filters: Vec<Vec<u8>>,
    pub needs: Vec<Vec<u8>>,
    pub binaries: Vec<Vec<u8>>,
    pub containers: Vec<Vec<u8>>,
    /// a manifest the preview could not read, named for the human; the install then refuses
    pub notes: Vec<Vec<u8>>,
    /// whether the extension manifest itself read, so needs, binaries, and containers are whole
    pub complete: bool,
}

/// The last path segment, the module's own name.
fn module_name(path: &[u8]) -> &[u8] {
    path.rsplit(|&c| c == b'/').next().unwrap_or(path)
}

/// Read one extension tree's declarations. A manifest the reader refuses is a note, never a
/// refusal here: the install still answers its own refusal after the preview.
pub(crate) fn read(tree: &[u8]) -> Decls {
    let mut d = Decls::default();
    let m = match extension_manifest(&q(&[tree, b"/manifest"])) {
        Ok(m) => m,
        Err(e) => {
            d.notes
                .push(q(&[b"the extension manifest cannot be read: ", &e]));
            return d;
        }
    };
    d.complete = true;
    for n in &m.needs {
        d.needs.push(n.text());
    }
    for b in &m.binaries {
        d.binaries
            .push(q(&[&b.installed, b" ", &b.platform, b" ", &b.file]));
    }
    for c in &m.containers {
        d.containers.push(q(&[&c.name, b" ", &c.file]));
    }
    for (kind, path) in &m.parts {
        if kind != b"module" {
            continue;
        }
        let file = q(&[tree, b"/.contexture/extensions/", path, b"/module"]);
        if is_file(&file) {
            add_module(&mut d, module_name(path), &file);
        }
    }
    d
}

/// Add one module manifest's declared commands, hooks, and filters under the module's name.
pub(crate) fn add_module(d: &mut Decls, name: &[u8], file: &[u8]) {
    match module_manifest(file) {
        Ok(m) => {
            for c in &m.commands {
                d.commands.push(q(&[name, b": ", &c.name]));
            }
            for h in &m.hooks {
                let mut row = q(&[name, b": ", &h.point]);
                if h.block {
                    row.extend_from_slice(b" block");
                }
                d.hooks.push(row);
            }
            for f in &m.filters {
                d.filters.push(q(&[name, b": ", &f.name]));
            }
        }
        Err(e) => d.notes.push(q(&[b"module '", name, b"': ", &e])),
    }
}

fn row(o: &mut Vec<u8>, key: &[u8], values: &[Vec<u8>]) {
    o.extend_from_slice(&q(&[b"  ", key, b": "]));
    if values.is_empty() {
        o.extend_from_slice(b"none");
    } else {
        o.extend_from_slice(&values.join(&b", "[..]));
    }
    o.push(b'\n');
}

/// One category's changed set: every new row not in the old, then every old row gone.
fn diff(old: &[Vec<u8>], new: &[Vec<u8>], kind: &[u8], out: &mut Vec<Vec<u8>>) {
    for n in new {
        if !old.iter().any(|o| o == n) {
            out.push(q(&[b"added ", kind, b" ", n]));
        }
    }
    for o in old {
        if !new.iter().any(|n| n == o) {
            out.push(q(&[b"removed ", kind, b" ", o]));
        }
    }
}

/// The preview text: the six declaration sections, a note per unreadable manifest, and, when an
/// installed copy is known, the changed set. `full` marks an old copy whose extension manifest
/// read too, so needs, binaries, and containers are compared; otherwise those sections print
/// without a comparison.
pub(crate) fn render(
    label: &[u8],
    name: &[u8],
    source: &[u8],
    new: &Decls,
    old: Option<(&Decls, bool)>,
) -> Vec<u8> {
    let mut o = q(&[label, b": preview of ", name, b" (", source, b")\n"]);
    row(&mut o, b"commands", &new.commands);
    row(&mut o, b"hooked events", &new.hooks);
    row(&mut o, b"filtered commands", &new.filters);
    row(&mut o, b"needs", &new.needs);
    row(&mut o, b"binaries", &new.binaries);
    row(&mut o, b"containers", &new.containers);
    for n in &new.notes {
        o.extend_from_slice(&q(&[b"  note: ", n, b"\n"]));
    }
    if let Some((old, full)) = old {
        let mut changes = Vec::new();
        diff(&old.commands, &new.commands, b"command", &mut changes);
        diff(&old.hooks, &new.hooks, b"hooked event", &mut changes);
        diff(
            &old.filters,
            &new.filters,
            b"filtered command",
            &mut changes,
        );
        if full {
            diff(&old.needs, &new.needs, b"need", &mut changes);
            diff(&old.binaries, &new.binaries, b"binary", &mut changes);
            diff(&old.containers, &new.containers, b"container", &mut changes);
        }
        o.extend_from_slice(b"  changed: ");
        if changes.is_empty() {
            o.extend_from_slice(b"none");
        } else {
            o.extend_from_slice(&changes.join(&b"; "[..]));
        }
        if !full {
            o.extend_from_slice(
                b" (needs, binaries, and containers are shown without a comparison)",
            );
        }
        o.push(b'\n');
    }
    o.extend_from_slice(b"  the command is the go; this preview prints before any write\n");
    o
}

#[cfg(test)]
mod tests {
    use super::{render, Decls};

    fn rows(v: &[&[u8]]) -> Vec<Vec<u8>> {
        v.iter().map(|r| r.to_vec()).collect()
    }

    #[test]
    fn a_preview_rows_every_section_and_the_changed_set() {
        let new = Decls {
            commands: rows(&[b"m: hello", b"m: hello2"]),
            hooks: rows(&[b"m: load-end block"]),
            filters: rows(&[b"m: f"]),
            needs: rows(&[b"sh"]),
            binaries: rows(&[b"modules/m/bin/tool aarch64-apple-darwin dist/tool"]),
            containers: Vec::new(),
            complete: true,
            ..Default::default()
        };
        let old = Decls {
            commands: rows(&[b"m: hello"]),
            hooks: new.hooks.clone(),
            filters: new.filters.clone(),
            needs: new.needs.clone(),
            binaries: new.binaries.clone(),
            containers: new.containers.clone(),
            ..Default::default()
        };
        let text = render(b"extension update", b"x", b"./x", &new, Some((&old, true)));
        let text = String::from_utf8_lossy(&text);
        assert!(text.starts_with("extension update: preview of x (./x)\n"));
        assert!(text.contains("  commands: m: hello, m: hello2\n"));
        assert!(text.contains("  hooked events: m: load-end block\n"));
        assert!(text.contains("  filtered commands: m: f\n"));
        assert!(text.contains("  needs: sh\n"));
        assert!(text.contains("  binaries: modules/m/bin/tool aarch64-apple-darwin dist/tool\n"));
        assert!(text.contains("  containers: none\n"));
        assert!(
            text.contains("  changed: added command m: hello2\n"),
            "{text}"
        );
        assert!(text.ends_with("  the command is the go; this preview prints before any write\n"));
    }

    #[test]
    fn an_incomplete_old_copy_marks_the_uncompared_sections() {
        let new = Decls {
            commands: rows(&[b"m: hello"]),
            ..Default::default()
        };
        let old = new.clone();
        let text = render(
            b"extension install",
            b"x",
            b"./x",
            &new,
            Some((&old, false)),
        );
        let text = String::from_utf8_lossy(&text);
        assert!(
            text.contains(
                "  changed: none (needs, binaries, and containers are shown without a comparison)\n"
            ),
            "{text}"
        );
    }
}
