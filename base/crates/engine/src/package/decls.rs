//! The declaration preview: what an extension declares, read from its own manifest and its
//! module parts' manifests without running any extension code, and the changed set against an
//! installed copy. The sections are the source's whole surface: commands, hooked events,
//! filtered commands, needs, binaries, and containers. A container row carries its name, its
//! declaration file, and the declaration's content (description, minting, and field lines), so
//! an update previews a changed declaration field by field before its command is the go.

use ctx_storage::sys::{is_file, q};

use super::manifest::parse as extension_manifest;
use crate::discovery::manifest as module_manifest;
use crate::store_verbs::declaration::declaration;

/// One container a manifest declares: its installed or declared name, its declaration file,
/// the content the store reads (its description, minting, and field lines), and a note when the
/// file is missing or malformed.
#[derive(Default, Clone)]
pub(crate) struct ContainerRow {
    pub name: Vec<u8>,
    pub file: Vec<u8>,
    pub lines: Vec<Vec<u8>>,
    pub note: Vec<u8>,
}

/// One extension's declarations as the preview reads them, each row already the line the
/// preview prints: a command as '<module>: <name>', a hook as '<module>: <point>[ block]'.
#[derive(Default, Clone)]
pub(crate) struct Decls {
    pub commands: Vec<Vec<u8>>,
    pub hooks: Vec<Vec<u8>>,
    pub filters: Vec<Vec<u8>>,
    pub needs: Vec<Vec<u8>>,
    pub binaries: Vec<Vec<u8>>,
    pub containers: Vec<ContainerRow>,
    /// a manifest the preview could not read, named for the human; the install then refuses
    pub notes: Vec<Vec<u8>>,
    /// whether the extension manifest itself read, so needs and binaries are whole
    pub complete: bool,
}

/// The last path segment, the module's own name.
fn module_name(path: &[u8]) -> &[u8] {
    path.rsplit(|&c| c == b'/').next().unwrap_or(path)
}

/// The canonical lines of one declaration, as the store keeps them: description, minting, and
/// field lines, without the owner, retired ids, or state the store adds.
pub(crate) fn declaration_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    let canonical = match declaration(bytes) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let Ok(rec) = ctx_storage::records::parse(&canonical) else {
        return Vec::new();
    };
    rec.emit(&[])
        .split(|&c| c == b'\n')
        .filter(|l| !l.is_empty())
        .map(<[u8]>::to_vec)
        .collect()
}

/// One container row from a tree: its name and file, the file read and validated the way the
/// install reads it, and a note when it is missing or malformed.
pub(crate) fn container_row(tree: &[u8], name: &[u8], file: &[u8]) -> ContainerRow {
    let mut row = ContainerRow {
        name: name.to_vec(),
        file: file.to_vec(),
        ..Default::default()
    };
    let path = q(&[tree, b"/", file]);
    if !is_file(&path) {
        row.note = q(&[
            b"the container declaration file '",
            file,
            b"' is missing from the extension folder",
        ]);
        return row;
    }
    let bytes = std::fs::read(ctx_storage::sys::path_of(&path)).unwrap_or_default();
    match declaration(&bytes) {
        Ok(_) => row.lines = declaration_lines(&bytes),
        Err(m) => row.note = q(&[b"the container declaration '", file, b"': ", &m]),
    }
    row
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
        d.containers.push(container_row(tree, &c.name, &c.file));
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

/// One container's changed set against the old copy: the identity row first (a new or gone
/// container, or another declaration file), then its content field by field.
fn diff_container(old: &ContainerRow, new: &ContainerRow, out: &mut Vec<Vec<u8>>) {
    if !old.file.is_empty() && !new.file.is_empty() && old.file != new.file {
        out.push(q(&[
            b"changed container ",
            &new.name,
            b": file ",
            &old.file,
            b" -> ",
            &new.file,
        ]));
    }
    let kind = q(&[b"container ", &new.name, b":"]);
    diff(&old.lines, &new.lines, &kind, out);
}

fn diff_containers(old: &[ContainerRow], new: &[ContainerRow], out: &mut Vec<Vec<u8>>) {
    for n in new {
        match old.iter().find(|o| o.name == n.name) {
            Some(o) => diff_container(o, n, out),
            None => out.push(q(&[b"added container ", &n.name, b" ", &n.file])),
        }
    }
    for o in old {
        if !new.iter().any(|n| n.name == o.name) {
            if o.file.is_empty() {
                out.push(q(&[b"removed container ", &o.name]));
            } else {
                out.push(q(&[b"removed container ", &o.name, b" ", &o.file]));
            }
        }
    }
}

/// The preview text: the six declaration sections with each container's content, a note per
/// unreadable manifest, and, when an installed copy is known, the changed set. `full` marks an
/// old copy whose extension manifest read too, so needs and binaries are compared; containers
/// are compared whenever the old copy carries them.
pub(crate) fn render(
    label: &[u8],
    name: &[u8],
    source: &[u8],
    new: &Decls,
    old: Option<(&Decls, bool)>,
    size: &[u8],
) -> Vec<u8> {
    let mut o = q(&[label, b": preview of ", name, b" (", source, b")\n"]);
    o.extend_from_slice(size);
    row(&mut o, b"commands", &new.commands);
    row(&mut o, b"hooked events", &new.hooks);
    row(&mut o, b"filtered commands", &new.filters);
    row(&mut o, b"needs", &new.needs);
    row(&mut o, b"binaries", &new.binaries);
    let ids: Vec<Vec<u8>> = new
        .containers
        .iter()
        .map(|c| q(&[&c.name, b" ", &c.file]))
        .collect();
    row(&mut o, b"containers", &ids);
    for c in &new.containers {
        for line in &c.lines {
            o.extend_from_slice(&q(&[b"    ", &c.name, b": ", line, b"\n"]));
        }
        if !c.note.is_empty() {
            o.extend_from_slice(&q(&[b"    ", &c.name, b": ", &c.note, b"\n"]));
        }
    }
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
        }
        diff_containers(&old.containers, &new.containers, &mut changes);
        o.extend_from_slice(b"  changed: ");
        if changes.is_empty() {
            o.extend_from_slice(b"none");
        } else {
            o.extend_from_slice(&changes.join(&b"; "[..]));
        }
        if !full {
            o.extend_from_slice(b" (needs and binaries are shown without a comparison)");
        }
        o.push(b'\n');
        for c in &new.containers {
            if old
                .containers
                .iter()
                .find(|o| o.name == c.name)
                .is_some_and(|o| {
                    o.lines != c.lines
                        || (!o.file.is_empty() && !c.file.is_empty() && o.file != c.file)
                })
            {
                o.extend_from_slice(&q(&[
                    b"  the records a changed declaration breaks: ctx store check ",
                    &c.name,
                    b" --declaration=<the extension folder>/",
                    &c.file,
                    b"\n",
                ]));
            }
        }
    }
    o.extend_from_slice(b"  the command is the go; this preview prints before any write\n");
    o
}

#[cfg(test)]
mod tests {
    use super::{render, ContainerRow, Decls};

    fn rows(v: &[&[u8]]) -> Vec<Vec<u8>> {
        v.iter().map(|r| r.to_vec()).collect()
    }

    fn con(name: &[u8], lines: &[&[u8]]) -> ContainerRow {
        ContainerRow {
            name: name.to_vec(),
            file: b"containers/x".to_vec(),
            lines: rows(lines),
            note: Vec::new(),
        }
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
        let text = render(
            b"extension update",
            b"x",
            b"./x",
            &new,
            Some((&old, true)),
            b"",
        );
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
            b"",
        );
        let text = String::from_utf8_lossy(&text);
        assert!(
            text.contains("  changed: none (needs and binaries are shown without a comparison)\n"),
            "{text}"
        );
    }

    #[test]
    fn a_changed_container_prints_its_content_and_the_field_diff() {
        let new = Decls {
            containers: vec![con(
                b"notes",
                &[
                    b"description: \"the notes\"",
                    b"minting: \"generated\"",
                    b"fields: \"title: required line\"",
                    b"fields: \"tags: optional line list\"",
                ],
            )],
            complete: true,
            ..Default::default()
        };
        let old = Decls {
            containers: vec![con(
                b"notes",
                &[
                    b"description: \"the notes\"",
                    b"minting: \"generated\"",
                    b"fields: \"title: required line\"",
                ],
            )],
            ..Default::default()
        };
        let text = render(
            b"extension update",
            b"x",
            b"./x",
            &new,
            Some((&old, true)),
            b"",
        );
        let text = String::from_utf8_lossy(&text);
        assert!(
            text.contains("  containers: notes containers/x\n"),
            "{text}"
        );
        assert!(
            text.contains("    notes: fields: \"tags: optional line list\"\n"),
            "{text}"
        );
        assert!(
            text.contains("changed: added container notes: fields: \"tags: optional line list\""),
            "{text}"
        );
        assert!(
            text.contains(
                "ctx store check notes --declaration=<the extension folder>/containers/x"
            ),
            "{text}"
        );
    }
}
