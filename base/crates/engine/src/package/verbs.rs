//! ctx extension: the builtin group answered before discovery. list, catalog, and info read the
//! declared, installed, and catalog extensions; catalog and info run no declared probe without
//! --probe and write nothing; install and uninstall check
//! their flags and the extension, run the installer or uninstaller in process from the workspace
//! root, handed that root (its answers in the environment it reads: CTX_PACKAGE_AS,
//! CTX_PACKAGE_DATA, CTX_PACKAGE_OLD, CTX_PACKAGE_DRIVER_CONFIG; CTX_ROOT exported for the
//! children it starts), and after rc 0 write or remove the extension's
//! `extension.<name>` line in the workspace configuration; the bare install installs every
//! declared feature extension the install record lacks.

use std::process::Command;

use ctx_storage::conf;
use ctx_storage::flags;
use ctx_storage::sys::{
    enter, exists, is_dir, is_file, mkdir_p, mktemp, names, path_of, placed, q, readable,
    searchable, writable,
};

use super::decls::{self, Decls};
use super::git;
use super::manifest::{parse as manifest, parse_bytes as manifest_bytes, Manifest};
use super::needs::{self, Answer};
use super::source::{self, Source};
use super::{answer_of, cache, captured, rec_file, Rec, Stop};
use crate::discovery::name_ok;
use crate::listing::Drawer;
use crate::stream::{Output, To};

const NAME_RULE: &[u8] = b"a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit";
const PKG_RULE: &[u8] = b"(letters, digits, dot, underscore, hyphen; not starting with a dot)";

fn out(b: &[u8], sink: &mut Output) {
    sink.put(To::Out, b);
}

/// `--help` or `-h`.
fn is_help(a: &[u8]) -> bool {
    matches!(
        flags::classify(a),
        flags::Kind::Flag {
            name: b"help",
            value: None
        } | flags::Kind::Short(b"-h")
    )
}

fn refuse(rc: i32, text: &[u8], sink: &mut Output) -> i32 {
    sink.err(&q(&[b"ctx: ", text, b"\n"]));
    rc
}

/// The old-copy answer a --backup-old or --delete-old flag names, or the refusal when the flag
/// repeats the answer already given or contradicts it.
fn old_answer_flag(old: &[u8], flag: &[u8], answer: &[u8]) -> Result<Vec<u8>, Vec<u8>> {
    if old == answer {
        Err(q(&[flag, b" is given twice"]))
    } else if !old.is_empty() {
        Err(b"--backup-old and --delete-old together; give the one answer the human chose".to_vec())
    } else {
        Ok(answer.to_vec())
    }
}

/// The refusal when a bare install carries --driver-config: no extension is named to set.
fn bare_driver_config_refusal(dcfg: &[u8]) -> Option<&'static [u8]> {
    if dcfg.is_empty() {
        None
    } else {
        Some(&b"extension install: --driver-config sets one driver extension's setting; name that extension"[..])
    }
}

/// The refusal when a verb other than install carries --driver-config: only an install sets a
/// driver extension's setting.
fn driver_config_verb_refusal(verb: &[u8]) -> Option<(i32, &'static [u8])> {
    if verb == b"install" {
        None
    } else {
        Some((
            1,
            &b"--driver-config sets a driver extension's setting at its install; an uninstall takes none"[..],
        ))
    }
}

/// An extension name: letters, digits, dot, underscore, hyphen, not empty and not starting with a
/// dot.
fn pkg_name_ok(n: &[u8]) -> bool {
    !n.is_empty()
        && n[0] != b'.'
        && n.iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

fn base(p: &[u8]) -> &[u8] {
    p.rsplit(|&c| c == b'/').next().unwrap_or(p)
}

/// The preview's fetch size line for a picked folder: its files and bytes.
fn fetch_size(files: u64, bytes: u64) -> Vec<u8> {
    q(&[
        b"  fetch: ",
        files.to_string().as_bytes(),
        b" files, ",
        bytes.to_string().as_bytes(),
        b" bytes\n",
    ])
}

/// The preview's archive size line: the length the server declared before the download.
fn archive_size(bytes: u64) -> Vec<u8> {
    q(&[
        b"  archive: ",
        bytes.to_string().as_bytes(),
        b" bytes (its length read before the download)\n",
    ])
}

/// The path a catalog's `./<sub>` names, when it stays under the catalog's own root: a catalog
/// file is fetched from a repository, so an entry source may not step out of its folder with
/// `..`. The path is logical, as the shell's cd reads it; a symlink inside the folder is the
/// remaining limit, shared with every other folder source.
fn catalog_inside(root: &[u8], sub: &[u8]) -> Option<Vec<u8>> {
    let root = ctx_storage::sys::logical(root);
    let p = ctx_storage::sys::logical(&q(&[&root, b"/", sub]));
    if p == root {
        return None;
    }
    let inside = if root.as_slice() == b"/" {
        p.first() == Some(&b'/')
    } else {
        p.strip_prefix(root.as_slice())
            .is_some_and(|rest| rest.first() == Some(&b'/'))
    };
    inside.then_some(p)
}

/// A repository-relative folder from the catalog's own subfolder and an entry's `./<sub>`: no
/// empty, dot, or traversal segment, so a catalog line cannot name a folder outside the tree.
fn repo_folder(cat: &[u8], sub: &[u8]) -> Option<Vec<u8>> {
    let mut parts: Vec<&[u8]> = Vec::new();
    for p in [cat, sub] {
        for s in p.split(|&c| c == b'/') {
            if s.is_empty() {
                continue;
            }
            if s == b"." || s == b".." || s.contains(&b'\\') {
                return None;
            }
            parts.push(s);
        }
    }
    (!parts.is_empty()).then(|| parts.join(&b'/'))
}

/// A pin as a list line words it: 'nothing' when the side carries none.
fn shown_pin(p: &[u8]) -> &[u8] {
    if p.is_empty() {
        b"nothing"
    } else {
        p
    }
}

/// awk '$1 == "<k>" { print $2; exit }' over an install record.
fn first_value(lines: &[Rec], k: &[u8]) -> Vec<u8> {
    lines
        .iter()
        .find(|r| r.f.first().is_some_and(|w| w == k))
        .and_then(|r| r.f.get(1).cloned())
        .unwrap_or_default()
}

/// A fetched repository's extension root: the repository itself when it holds a manifest or a
/// catalog file, its one child extension folder when it holds exactly one, else the refusal: a
/// repository holding several extension folders and no catalog file names them and the form one
/// takes (owner/repo/<subfolder>@<ref>, or a catalog file for a git URL, which has no subfolder).
fn repo_root(
    root: Vec<u8>,
    label: &[u8],
    shown: &[u8],
    form: Option<&[u8]>,
    reference: &[u8],
    sink: &mut Output,
) -> Result<Vec<u8>, i32> {
    if is_file(&q(&[&root, b"/manifest"])) || is_file(&q(&[&root, b"/catalog"])) {
        return Ok(root);
    }
    let mut kids: Vec<Vec<u8>> = names(&root)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| {
            n.first() != Some(&b'.')
                && is_dir(&q(&[&root, b"/", n]))
                && is_file(&q(&[&root, b"/", n, b"/manifest"]))
        })
        .collect();
    kids.sort();
    match kids.len() {
        0 => Ok(root),
        1 => Ok(q(&[&root, b"/", &kids[0]])),
        _ => {
            let list: Vec<&[u8]> = kids.iter().map(Vec::as_slice).collect();
            let next = match form {
                Some(p) => {
                    let r = if reference.is_empty() {
                        b"HEAD".as_slice()
                    } else {
                        reference
                    };
                    q(&[
                        b"name one as ",
                        p,
                        b"/<subfolder>@",
                        r,
                        b" (for example ",
                        p,
                        b"/",
                        &kids[0],
                        b"@",
                        r,
                        b")",
                    ])
                }
                None => b"a git URL names no subfolder, so add a catalog file to the repository or install one of its extension folders from a checkout".to_vec(),
            };
            Err(refuse(
                1,
                &q(&[
                    label,
                    b": the repository '",
                    shown,
                    b"' holds several extensions and no catalog file: ",
                    &list.join(&b", "[..]),
                    b"; ",
                    &next,
                ]),
                sink,
            ))
        }
    }
}

const HELP: &[u8] = b"ctx extension: install, update, or remove an extension through the core extension installer, each only on the human's explicit go at the act, which the verb never checks, or search and inspect the declared, installed, and catalog extensions; new writes a skeleton and check reads an extension source folder; guide reads the built-in authoring guide in layers; search and info read the local folders and the cache, and --fetch fetches into the cache on the human's go\n\nusage:\n";

const INSTALL_HELP: &[u8] = b"usage: ctx extension install [<extension>] [--as=<module>=<alias>|--as=container:<name>=<alias>]... [--keep-data|--delete-data] [--backup-old|--delete-old] [--driver-config=<key>=<value>]...
installs or updates the extension into this workspace's extension root through the core extension installer, records it, runs its lifecycle actions, and recomposes the law layer
driver extensions are off until the storage move is reworked: a driver extension's install refuses up front at either record format, before any file lands, with rc 1 and one plain line saying so, nothing installed (ERR_INVALID_TRANSITION); when reworked, a driver extension's install moves the record from posix into its driver, its driver passes the storage core's behavior test and every namespace is copied under the storage moving freeze, verified, and switched to, and one driver extension is installed at a time
--backup-old, --delete-old: the answer for the old copy the move leaves (the posix records on an install, the driver's own storage on a format change's move out): backed up into the drawer's backups, named by the run's stamp alone, or deleted; with neither, a terminal is asked once when the old copy holds a record, and a run with no terminal (an agent's, or any run under ctx run) refuses naming both flags, so the agent relays the question and never picks one; either flag changes nothing where no old copy holds a record or on a feature extension
--driver-config=<key>=<value> (repeatable): a setting the driver's config schema declares, checked against its type and written as storage.<key> before the move; a required setting with no default is asked like the old copy or refused naming this flag; a feature extension, a bare install, an undeclared key, or a bad value refuses before anything is written, and so does a changed setting on a reinstall at the same format
<extension>, in the fixed order the source takes: a leading dot or slash (a Windows drive letter too) is a folder path, read from the working folder; an http or https URL ending .tar.gz, .tgz, or .zip is an archive, downloaded into the per machine cache (CTX_CACHE overrides the OS cache folder), its sha256 checked against the #sha256=<hex> fragment or the computed one, extracted with tar or unzip, and installed from the cache; a value holding :// or the scp host:path form is a git URL with its ref after the last #, fetched with the machine's git (no git refuses naming the need) into the per machine cache keyed by the source and the exact commit, its ref resolved to that commit and the tree at the commit and subfolder taken; a GitHub owner/repo[/subfolder] with its ref after the last @ is fetched the same way through https://github.com; a catalog name (letters, digits, dot, underscore, hyphen; not starting with a dot) resolves .contexture/catalog/<name> (falling back to extensions/<name>) at the workspace root first, then the configured catalog.<name> lines in the workspace configuration, each a GitHub owner/repo[/subfolder]@<ref>, a git URL, or a folder with a catalog file; a name in more than one catalog refuses and asks for name@catalog, and name@catalog chooses one; a catalog file holds one '<name> <source> [<description>]' line per extension, a ./<subfolder> source relative to the catalog's folder; either way the extension lands in the workspace this engine serves
the installed name is the subfolder's, else the repository's or the archive's top folder's, refused when it breaks the extension name rule
before the installer writes, the declarations print: commands, hooked events, filtered commands, needs, binaries, and containers with each declaration's content, and on a re-install the changed set against the installed copy, a changed container field by field
bare: ctx extension install with no extension installs every extension the workspace configuration declares (one extension.<name>: <source> [pin=<sha256 or commit>] [ref=<git ref>] [--as=<module>=<alias>]... [--as=container:<name>=<alias>]... line each) and the install record lacks, each with its declared flags and pin; a git source's pin is its exact commit, so the fetch takes that commit and never a ref's newer one; a declared driver extension is left out with one line naming it, since driver extensions are off until the storage move is reworked and its install refuses at either record format, so it installs only by name once the rework lands (ctx extension install <name>) and ctx extension list keeps it declared and not installed; nothing pending prints one line rc 0; a configuration line is never a go, the bare install is itself the act
an install writes its extension.<name> line (the source as given: a path inside the workspace relative to its root, a catalog name, an archive's URL, a GitHub source with its ref after @, or a git URL with its ref as its own ref=<ref> token, since an unquoted configuration value cuts at a #; an archive's exact sha256 as pin=<hex>, a git source's exact commit as pin=<40 or 64 hex>, and a folder source with no pin; every alias the record holds) and an uninstall removes it
--as=<module>=<alias> (repeatable, one per module): installs that module of the extension under the alias, its folder, laws, lifecycle scripts, namespace, and storage root taking the alias (a root its data file declares applies only under its own name), recorded so a re-install without the flag keeps it; a module name taken by a builtin, a workspace module, or a reserved name installs the newcomer as <extension>-<module>, the install saying the chosen name and recording it as --as=<original>=<installed> on the extension line, so a fresh clone's bare install reproduces it, and --as still overrides; only an invalid or taken automatic name refuses naming --as, and a storage root another installed module resolves to refuses naming --as
--as=container:<name>=<alias> (repeatable, one per container): installs the extension's container under the alias when its name is taken (a live declaration of the same name folded ASCII case, another extension's or a workspace's, refuses asking for this alias; a name whose declaration was dropped is free), recorded on the extension line so a fresh clone's bare install reproduces it; a container is never renamed automatically
a '# container: <name> <declaration file>' line declares a store container at install with this extension as its owner: the file is relative to the extension folder and outside .contexture, read at install and update only, and holds the declaration the store keeps (description, minting, and fields lines); the owner is the store's kept line, so ctx store set or delete of the declaration refuses naming the extension, and ctx store get prints the owner line only when set; the uninstall's keep or delete answer covers it (keep leaves it live and owned; delete removes its records and drops its declaration with every id retired); a declaration that fails after the overlay leaves the overlay and its record in place, and the next install of the extension declares it
--keep-data, --delete-data: the answer for a container the new manifest no longer declares and the store still holds live: keep leaves it live and owned, delete removes its records and drops its declaration with every id retired; with neither, a terminal is asked once when such a container holds, and a run with no terminal refuses naming each container with its record count and both flags, so the agent relays the question and never picks one; a record's container line with no live declaration reads absent and needs no answer
a run killed outright inside its overlay leaves its note in the install record area, and the next install, uninstall, or bare install of the extension settles it before it starts: back to the recorded state when the record did not land, forward when it did, and a live run's note is never touched
an install runs only on the human's explicit go at the act; this verb checks no go: the gate binds the act, never the doorway
exit codes: 0 installed or updated (a driver extension install refuses rc 1 while driver extensions are off until the storage move is reworked; an old copy step, driver finish, extension install hook, or recompose that then fails only warns, naming how to finish it); 1 a refusal (a usage error, a malformed name, no such extension, a collision, a missing answer, a driver extension install off until the storage move is reworked); 2 an environment or I/O failure (a read-only extension root, a failed lifecycle action or recompose, a driver run that failed and was unwound); 129, 130, 143 a run stopped by a hangup, interrupt, or termination ctx receives: a driver run unwound; a feature run stopped at its next step, nothing changed before its overlay, and once its record lands the extension installed but its extension line unwritten, its hooks and recompose not yet started left unrun, which running the install again finishes
";

const UNINSTALL_HELP: &[u8] = b"usage: ctx extension uninstall <extension> [--keep-data|--delete-data] [--backup-old|--delete-old]
removes an installed extension from this workspace's extension root through the core extension uninstaller, running its uninstall actions first and preserving a file changed after install, then recomposes the law layer and removes the extension's extension.<name> line from the workspace configuration
driver extensions are off until the storage move is reworked: a driver extension's uninstall at record format 2 refuses before the storage moving freeze is taken, with rc 1 and one plain line, nothing removed, no marker and no run folder left, and no recovery promised (ERR_INVALID_TRANSITION); when reworked, a driver extension that is the configured driver first moves the record back into posix under the storage moving freeze, verified, and switched to, then its driver backs up or deletes its own storage, the old copy, as the human answers with --backup-old or --delete-old (asked or refused as at an install), and its settings are unset; any failure through the verify leaves the driver installed and configured; a driver extension installed and not configured moves nothing, its old storage backed up or deleted the same way when it still holds a record
<extension>: the installed extension's name (its .contexture/catalog/<name> or extensions/<name> folder, when present, passes as the extension folder); a value holding a slash is an extension folder path, read from the working folder; either way the extension leaves the workspace this engine serves
the data answer: a module of the extension that declares data and holds a key, or a container it owns that is still live, needs the human's answer before anything is removed: keep retains its data declaration (a module's) and its container declaration with the owner, so both stay reachable and a container lives and stays owned; delete removes every key a module holds and every record a container holds and drops its declaration with every id retired, which cannot be undone
--keep-data, --delete-data: the answer given ahead; with neither, a terminal is asked once, and a run with no terminal (an agent's, or any run under ctx run) refuses naming each namespace with its key count, each live container with its record count, and both flags, so the agent relays the question to the human and never picks one; either flag on an extension holding no data and no live container changes nothing
kept data and kept containers whose extension is not installed: --delete-data deletes them by the extension's name, --keep-data leaves them; ctx extension list names each kept namespace and the record's container lines, and a recorded container with no live declaration reads absent
a run killed outright inside its overlay leaves its note in the install record area, and the next install, uninstall, or bare install of the extension settles it before it starts: back to the recorded state when the record did not land, forward when it did, and a live run's note is never touched
an uninstall runs only on the human's explicit go at the act; this verb checks no go: the gate binds the act, never the doorway
exit codes: 0 removed; 1 a refusal (a usage error, a malformed name, an extension not installed, both data flags, both old copy flags, no answer, a driver extension uninstall off until the storage move is reworked at record format 2); 2 an environment or I/O failure (a read-only root, a failed lifecycle action, delete, or recompose, a driver's move back that failed and was unwound, or a driver finish that failed after the move, the extension then kept installed and not configured); 129, 130, 143 a run stopped by a hangup, interrupt, or termination ctx receives: a driver's move back unwound; a feature run stopped at its next step, and once its files are removed its extension line is kept and its data deletes and the recompose wait for the next run, which ctx extension list names as drift
";

const UPDATE_HELP: &[u8] = b"usage: ctx extension update <extension>... [--keep-data|--delete-data]
fetches each named extension's declared source again: a git URL or GitHub source resolves its ref to an exact commit, and an archive URL is re-fetched and its sha256 computed; when the resolved commit or the computed sha256 differs from the install record's pin, the new tree installs and the extension.<name> line's pin and the record's pin move together; the source and its ref stay as given
a folder source has no ref to follow and refuses naming ctx extension install ./<path>; a catalog source has no ref to follow and refuses naming ctx extension install <name>; an extension declared but not installed refuses naming ctx extension install <name>; a driver extension refuses naming ctx extension install <name>, since its install moves the record
an extension already installed at the resolved commit or archive content moves only its configuration line's pin when that pin drifted, printing that the pin moved, and prints up to date when neither pin moved; an unchanged archive writes nothing, since only changed content installs
the preview prints first: commands, hooked events, filtered commands, needs, binaries, and containers with each declaration's content, and the changed set against the installed tree, a changed container field by field; a container the new tree no longer declares takes the keep or delete answer (--keep-data or --delete-data, asked as at an uninstall) before any write
update runs only on the human's explicit go at the act; this verb checks no go
exit codes: 0 updated, the pin moved, or up to date; 1 a refusal (a usage error, an undeclared or uninstalled extension, a source with no ref to follow, a driver extension, a malformed source or pin, both data flags, no answer); 2 an environment or I/O failure (no git, a failed fetch or checkout or download, a read-only extension root, a failed lifecycle action or recompose)
";

const LIST_HELP: &[u8] = b"usage: ctx extension list
prints one line per extension the workspace configuration declares or the install records hold, in name order: installed with its version, modules, and containers (an alias read as <alias> (alias of <module> or <name>)), or declared and not installed; then one closing line counting the declared, the installed, and the drift
drift: an extension declared but not installed, installed but not declared, or installed at a version other than its declared source's, or its record's pin other than the configuration's (an archive's sha256 or a git source's exact commit)
a record without module lines reads as plainly installed, never an error
kept data: one line per namespace whose data an uninstall kept, before the closing line: the extension that kept it, its key count (unknown when the count fails), and the two ways forward, installing that extension again or deleting the data with ctx extension uninstall <extension> --delete-data
read only: it writes nothing and installs nothing, and needs no go
exit codes: 0 the listing; 1 an argument; 2 an install record area or record that exists but cannot be read
";

const CATALOG_HELP: &[u8] = b"usage: ctx extension catalog [<sub-verb>] [--names] [--probe|--no-probe] [--json]
lists the workspace's local catalog extensions from .contexture/catalog/ (falling back to extensions/) with metadata, os and needs resolved to found and met, install status, and the declared probe's readiness, sorted by name; this bare form is the compatibility listing of the local folders, and ctx extension search is its successor over every catalog, local, configured, and official
sub-verbs:
  add <name> <address>     write a catalog.<name> line: a GitHub owner/repo[/subfolder]@<ref> or a git URL with an optional pin=<40 or 64 hex commit>, or a folder path (a folder carries no pin)
  remove <name>            remove a configured catalog; an ordinary one loses its line, the official one turns off with catalog.official: none; installed extensions stay
  list                     name the configured catalogs in file order, the official default included
  update <name>...         resolve each catalog's ref to its exact commit, pin the line when it has no pin, move the pin when the ref moved; installed extensions stay
the official catalog is the schema default ahmetegesel/contexture/extensions@v<version>, pinned to the release tag this ctx was built from; catalog.official: none turns it off, and a workspace line replaces it
--names: print sorted catalog extension names, one per line, without probing (cannot combine with --json or --probe)
--probe: run each declared readiness probe, extension code, on the human's explicit go at the act; the verb checks no go
--no-probe: skip the declared readiness probe (the default; an explicit skip); each need is still resolved to found and met (a ranged need runs its version flag)
--json: emit one compact JSON object on stdout
read only by default: the bare listing and list run no extension code, install nothing, and write no workspace data or configuration; the bare listing's need check uses the verb's scratch folder under the workspace's scratch drawer, a ranged need running its version capture there too; --probe runs only the declared probe; add, remove, and update write the workspace configuration alone
exit codes: 0 the listing or the change (even when the listing is empty or probes report partial, unmet, or error); 1 a bad flag, unexpected argument, malformed name or address, or an unknown catalog; 2 an install record area or record that exists but cannot be read, or the configuration cannot be read or written
";

const ADD_HELP: &[u8] = b"usage: ctx extension catalog add <name> <address>
writes the catalog.<name> line in the workspace configuration, replacing a line of that name; no extension installs and nothing is fetched
<address>: a GitHub owner/repo[/subfolder]@<ref> or a git URL, each with an optional pin=<40 or 64 hex commit>, or a folder path read under the workspace root (a folder carries no pin); an archive or another catalog name is not an address
<name>: letters, digits, dot, underscore, and hyphen, not starting with a dot
exit codes: 0 the line written; 1 a malformed name or address, none, or an address that is not a git repository or a folder; 2 the configuration cannot be read or written
";

const REMOVE_HELP: &[u8] = b"usage: ctx extension catalog remove <name>
removes a configured catalog: an ordinary name loses its catalog.<name> line; the official catalog turns off with catalog.official: none, since the schema default would return without it; an installed extension stays installed and keeps its own source and pin
exit codes: 0 removed or already off; 1 a malformed or unknown catalog name; 2 the configuration cannot be read or written
";

const CATALOG_LIST_HELP: &[u8] = b"usage: ctx extension catalog list
names the configured catalogs in file order: each one's address, its pin when it holds one, and the official default marked; the official catalog turned off is named so, and the closing line counts the configured ones; read only
exit codes: 0 the listing; 1 an argument; 2 the configuration cannot be read
";

const CATALOG_UPDATE_HELP: &[u8] = b"usage: ctx extension catalog update <name>...
fetches each named catalog's source again, resolves its ref to its exact commit, and moves the catalog.<name> line's pin when the commit moved; a line with no pin is pinned to the resolved commit, an unchanged ref prints up to date, and installed extensions keep their own source and pin; a local folder catalog has no commit to move; it installs nothing
exit codes: 0 pinned, moved, or up to date; 1 a malformed or unknown catalog, the official catalog off, or a local folder; 2 a fetch, cache, or configuration failure
";

const SEARCH_HELP: &[u8] = b"usage: ctx extension search [<text>] [--fetch] [--probe|--no-probe] [--json]
lists every entry of every catalog: the workspace's local catalog folders first, then the configured catalogs in file order, then the official catalog; no text lists all, and <text> filters case-insensitively over the name, name@<catalog>, catalog, description, and source
readiness prints only for an entry whose tree the cache or the local folder holds: its version, kind, os, needs resolved to found and met, and the declared probe (not run unless --probe); an entry the cache does not hold prints not cached, naming the install that fetches its tree and the info --fetch that reads its manifest; a held tree whose manifest cannot be read prints unreadable manifest with the parse error; a configured catalog the cache does not hold prints its name and the act that caches it
a configured entry is addressed name@<catalog>; a name in more than one configured catalog is named with both and the name@<catalog> form; a local entry stays the bare name, since the installer reads the local folder first
--fetch: fetch each configured catalog's list into the per machine cache, on the human's explicit go at the act; the verb checks no go; it fetches no outside entry's tree, so readiness still shows what the cache already holds
--probe: run each listed cached entry's declared probe, extension code, on the human's explicit go at the act; the verb checks no go
--no-probe: skip the declared probe (the default; an explicit skip); each need is still resolved to found and met
--json: emit one compact JSON object on stdout
read only by default: it reads the local folders and the cache, installs nothing, and writes no workspace data or configuration; reading a held tree's needs uses the verb's scratch folder under the workspace's scratch drawer, a ranged need running its version capture there too; --fetch and --probe are the two acts
exit codes: 0 the listing (even when a catalog is not cached, a listed probe reports partial, unmet, or error, or the listing is empty); 1 a bad flag, a malformed catalog line, or an unexpected argument; 2 a fetch or cache read failure while --fetch, or an unreadable workspace configuration
";

const INFO_HELP: &[u8] = b"usage: ctx extension info <extension> [--fetch] [--probe|--no-probe] [--json]
shows one extension's manifest metadata, parts, os and needs resolved to found and met, install status, and the declared probe's readiness, read from the workspace's local catalog folders or the per machine cache
<extension>: an extension name, a name@<catalog> (a configured catalog), or an extension folder path holding a slash; a name resolves the local catalog folders first, then the configured catalogs in file order, then the official catalog
read only by default: it reads the local folder or the cache, installs nothing, and writes no workspace data or configuration; reading a held tree's needs uses the verb's scratch folder under the workspace's scratch drawer, a ranged need running its version capture there too; a manifest the cache does not hold refuses naming --fetch
--fetch: fetch the extension's catalog list and its manifest file into the per machine cache, on the human's explicit go at the act; the picked tree arrives at install, never here; a named catalog fetches that catalog's list alone, while an unqualified name reads every configured list, since its owner cannot be proven otherwise; the verb checks no go; it installs nothing and writes no configuration; a folder is read directly and refuses this flag
--probe: run the declared readiness probe, extension code, on the human's explicit go at the act; when --fetch holds only the manifest, it refuses, since the probe program lives in the tree, naming the install that fetches it; the verb checks no go
--no-probe: skip the declared readiness probe (the default; an explicit skip); each need is still resolved to found and met
--json: emit one compact JSON object on stdout
a name in more than one configured catalog refuses naming both and the name@<catalog> form
exit codes: 0 info printed (even when the probe is partial, unmet, or error); 1 a bad flag, a missing or ambiguous extension, a malformed manifest, a manifest the cache does not hold without --fetch, a probe over a manifest-only fetch, or --fetch with a folder; 2 a path, fetch, cache, or install record failure
";

const NEW_HELP: &[u8] = b"usage: ctx extension new <name> [--lang=none|sh|python|go]
writes a working extension skeleton at ./<name> under the caller's working folder, refusing any existing entry there
none (the default) writes declarations only: a law fragment, a rhythm, and a container; sh, python, and go write a module with one command, its help, its data declaration, and its law fragment; the go skeleton ships its source and declares the go need, and the author's build makes its binaries
a module whose name is taken installs as <extension>-<module>; the skeleton's help names the installed name, and ctx extension list answers it
the skeleton passes ctx extension check unchanged; edit it, then install it on the human's explicit go at the act
--lang: none (the default), sh, python, or go
exit codes: 0 created; 1 a refusal (a usage error, a malformed name, an unknown language, an existing entry); 2 a write failure
";

const CHECK_HELP: &[u8] = b"usage: ctx extension check <folder>
runs the conformance checks over an extension source folder (the folder ctx extension install takes) and prints one pass or fail line per check: manifest grammar, declared files (the container declarations included), needs and binaries, data file grammar, command without help, then a live run in a scratch workspace under the drawer's .contexture/tmp: the install, each command's help, the hooks at their points, a filter over a sample stream, data written outside ctx _data, the uninstall leaving no file, and kept data found on reinstall; a driver extension runs the shipped differential behavior test on its driver part
<folder>: a path read from the working folder
the extension and the workspace are not written: the live run's scratch is removed, its root and ceiling pinned to it, and no extension cache is made
a data file root, namespace, or suffix that yields a file name Windows cannot store (a reserved device name, a trailing dot, or a colon) warns rather than refuses, since the reader refuses none and a refusal would lock existing data
exit codes: 0 every check passes; 1 a check fails, or the folder or its manifest is absent; 2 the check's scratch cannot be made
";

const GUIDE_HELP: &[u8] = super::guide::HELP;

/// One extension run's answers, as the shell exported them to the installer and uninstaller.
struct Answers {
    old: Vec<u8>,
    dcfg: Vec<u8>,
    pin: Vec<u8>,
}

/// A source resolved to the extension tree the installer reads and the line it writes.
struct Target {
    root: Vec<u8>,
    source: Vec<u8>,
    pin: Vec<u8>,
    /// a git URL's ref, written to the line as its own ref= token since a configuration value
    /// cuts at a #; empty for every other form, whose ref rides in the source
    reference: Vec<u8>,
    /// the preview's fetch size line, when the source carries one: the picked folder's files and
    /// bytes, or the archive's declared length read before its download
    size: Vec<u8>,
}

/// One configured catalog's address, parsed: a local folder, a GitHub source, or a git URL. The
/// pin, when the line carries one, makes the catalog fetch that commit rather than its ref's
/// newest one.
enum Catalog {
    Local(Vec<u8>),
    GitHub {
        url: Vec<u8>,
        sub: Vec<u8>,
        reference: Vec<u8>,
        path: Vec<u8>,
        pin: Vec<u8>,
    },
    Git {
        url: Vec<u8>,
        reference: Vec<u8>,
        pin: Vec<u8>,
    },
}

/// One configured catalog: its name, its source, its pinned commit (empty when none), and
/// whether it is the official schema default rather than a workspace line.
struct CatalogRow {
    name: Vec<u8>,
    source: Vec<u8>,
    pin: Vec<u8>,
    default: bool,
}

/// The configured catalogs in file order, and whether a catalog.official: none line turned the
/// official default off.
struct CatalogSet {
    rows: Vec<CatalogRow>,
    official_off: bool,
}

/// Where a catalog entry's source resolves, for a ./<subfolder> source and the line it writes.
#[derive(Clone)]
enum Origin {
    Local,
    GitHub {
        path: Vec<u8>,
        reference: Vec<u8>,
        commit: Vec<u8>,
    },
    Git,
}

/// One catalog file line: the extension name, its source, and the one line description after it.
#[derive(Clone)]
struct CatalogLine {
    name: Vec<u8>,
    source: Vec<u8>,
    desc: Vec<u8>,
}

/// One catalog as search reads it: the local catalog, one configured catalog, or the official.
/// `root` is the catalog's folder or the cached repository subfolder; `commit` its exact commit
/// when a fetched git source. A catalog the cache does not hold carries the reason in `note` and
/// no entries.
struct CatalogView {
    name: Vec<u8>,
    source: Vec<u8>,
    origin: Origin,
    root: Option<Vec<u8>>,
    commit: Vec<u8>,
    entries: Vec<CatalogLine>,
    note: Vec<u8>,
    failed: bool,
    default: bool,
    /// The workspace's own local catalog folders, the pseudo catalog the listing reads first;
    /// a configured catalog named local is a distinct view and its rows take name@local.
    workspace_local: bool,
}

/// One catalog read for the selection side: the exact commit, its entries, and the full checkout
/// root an install left for readiness, when one exists.
struct CatalogRead {
    commit: Vec<u8>,
    entries: Vec<CatalogLine>,
    root: Option<Vec<u8>>,
}

/// One search row before it prints: the resolved entry, its probe answer, its needs answers,
/// and whether the workspace configuration declares it.
struct SearchHit {
    ev: EntryView,
    probe: Option<Probe>,
    answers: Vec<Answer>,
    declared: bool,
}

/// One catalog entry resolved for search or info: its address, its source, the tree a cache or
/// the local folder holds, its manifest when readable, and the act that would fetch it when not.
struct EntryView {
    name: Vec<u8>,
    catalog: Vec<u8>,
    address: Vec<u8>,
    source: Vec<u8>,
    resolved: Vec<u8>,
    desc: Vec<u8>,
    local: bool,
    root: Option<Vec<u8>>,
    commit: Vec<u8>,
    sha: Vec<u8>,
    manifest: Option<Manifest>,
    note: Vec<u8>,
    failed: bool,
    /// The workspace's local catalog folders (the bare-name address), not a configured catalog
    /// that happens to be named local.
    workspace_local: bool,
}

struct P<'a> {
    d: &'a Drawer,
    state: Vec<u8>,
}

pub fn main(d: &Drawer, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    crate::children::sweep(&d.tmp(), sink);
    let p = P {
        d,
        state: q(&[&d.dir, b"/extensions/.state"]),
    };
    if let Some(k) = p.legacy() {
        return refuse(
            1,
            &q(&[
                b"extension: the workspace configuration holds the retired line '",
                &k,
                b"'; run ctx migrate to rewrite package.<name> lines as extension.<name>",
            ]),
            sink,
        );
    }
    let verb = args.first().map(Vec::as_slice);
    let help_word = match verb {
        None => true,
        Some(v) => v.is_empty() || v == b"help" || is_help(v),
    };
    if help_word {
        if args.len() > 1 {
            return refuse(1, &q(&[b"extension: ", verb.unwrap_or_default(), b" takes no argument; ctx extension <sub-verb> --help prints one sub-verb's detail"]), sink);
        }
        let mut o = HELP.to_vec();
        for l in [
            crate::help_texts::PACKAGE_INSTALL,
            crate::help_texts::PACKAGE_UNINSTALL,
            crate::help_texts::PACKAGE_UPDATE,
            crate::help_texts::PACKAGE_LIST,
            crate::help_texts::PACKAGE_SEARCH,
            crate::help_texts::PACKAGE_CATALOG,
            crate::help_texts::PACKAGE_INFO,
            crate::help_texts::PACKAGE_GUIDE,
            crate::help_texts::PACKAGE_NEW,
            crate::help_texts::PACKAGE_CHECK,
        ] {
            o.extend_from_slice(&q(&[l, b"\n"]));
        }
        o.extend_from_slice(b"  ctx extension <sub-verb> --help    one sub-verb's detail\n");
        out(&o, sink);
        return 0;
    }
    match verb {
        Some(
            b"install" | b"uninstall" | b"update" | b"list" | b"search" | b"catalog" | b"info"
            | b"guide" | b"new" | b"check",
        )
        | None => {}
        Some(other) => {
            return refuse(1, &q(&[b"extension: unknown sub-verb: ", other, b" (ctx extension install, ctx extension uninstall, ctx extension update, ctx extension list, ctx extension search, ctx extension catalog, ctx extension info, ctx extension guide, ctx extension new, or ctx extension check)"]), sink);
        }
    }
    let verb = verb.unwrap_or_default();
    let rest = &args[1..];
    if rest.len() == 1 && is_help(&rest[0]) {
        out(
            match verb {
                b"install" => INSTALL_HELP,
                b"uninstall" => UNINSTALL_HELP,
                b"update" => UPDATE_HELP,
                b"list" => LIST_HELP,
                b"search" => SEARCH_HELP,
                b"catalog" => CATALOG_HELP,
                b"guide" => GUIDE_HELP,
                b"new" => NEW_HELP,
                b"check" => CHECK_HELP,
                _ => INFO_HELP,
            },
            sink,
        );
        return 0;
    }
    match verb {
        b"list" if !rest.is_empty() => refuse(
            1,
            b"extension list: takes no argument (ctx extension list --help prints its detail)",
            sink,
        ),
        b"new" => super::authoring::new(rest, sink),
        b"check" => super::authoring::check(d, rest, sink),
        b"guide" => super::guide::run(rest, sink),
        b"list" => p.list(sink),
        b"update" => p.update(rest, sink),
        b"search" => p.search(rest, sink),
        b"catalog" => p.catalog(rest, sink),
        b"info" => p.info(rest, sink),
        _ => p.run_verb(verb, rest, sink),
    }
}

/// package_as_ok: one --as=<module>=<alias> or --as=container:<name>=<alias> flag, both sides
/// by their own name rule; else the refusal's text.
fn as_ok(flag: &[u8]) -> Result<(), Vec<u8>> {
    let pair = match flags::classify(flag) {
        flags::Kind::Flag {
            name: b"as",
            value: Some(v),
        } => v,
        _ => &[],
    };
    if let Some(rest) = pair.strip_prefix(b"container:") {
        let shaped = rest
            .iter()
            .enumerate()
            .any(|(i, &c)| c == b'=' && i >= 1 && i + 1 < rest.len());
        if !shaped {
            return Err(q(&[
                b"malformed --as '",
                flag,
                b"' (--as=container:<name>=<alias>)",
            ]));
        }
        let eq = rest.iter().position(|&c| c == b'=').unwrap_or(rest.len());
        let (n, a) = (&rest[..eq], &rest[(eq + 1).min(rest.len())..]);
        if !crate::store_verbs::wire::word_ok(n) || !crate::store_verbs::wire::word_ok(a) {
            return Err(q(&[
                b"malformed --as '",
                flag,
                b"': a container name is letters, digits, underscore, and dash, starting with a letter or digit",
            ]));
        }
        if n == b"containers" || a == b"containers" {
            return Err(q(&[
                b"malformed --as '",
                flag,
                b"': 'containers' is the store's reserved name",
            ]));
        }
        return Ok(());
    }
    let shaped = pair
        .iter()
        .enumerate()
        .any(|(i, &c)| c == b'=' && i >= 1 && i + 1 < pair.len());
    if !shaped {
        return Err(q(&[
            b"malformed --as '",
            flag,
            b"' (--as=<module>=<alias>)",
        ]));
    }
    let eq = pair.iter().position(|&c| c == b'=').unwrap_or(pair.len());
    let (m, a) = (&pair[..eq], &pair[(eq + 1).min(pair.len())..]);
    if !name_ok(m) || !name_ok(a) {
        return Err(q(&[b"malformed --as '", flag, b"': ", NAME_RULE]));
    }
    Ok(())
}

/// JSON's string of a value as the shell's awk wrote it: the backslash and the quote escaped,
/// every control byte as \n, \t, \r, or a \u escape.
fn jq(s: &[u8]) -> Vec<u8> {
    let mut o = vec![b'"'];
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            1..=31 | 127 => o.extend_from_slice(format!("\\u{c:04x}").as_bytes()),
            _ => o.push(c),
        }
    }
    o.push(b'"');
    o
}

fn jopt(s: &[u8]) -> Vec<u8> {
    if s.is_empty() {
        b"null".to_vec()
    } else {
        jq(s)
    }
}

fn jlist<'x>(items: impl Iterator<Item = &'x [u8]>) -> Vec<u8> {
    let parts: Vec<Vec<u8>> = items.filter(|t| !t.is_empty()).map(jq).collect();
    q(&[b"[", &parts.join(&b","[..]), b"]"])
}

fn jbool(b: bool) -> &'static [u8] {
    if b {
        b"true"
    } else {
        b"false"
    }
}

/// A case-insensitive substring match over a listing's searchable text.
fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.len() >= needle.len()
        && hay
            .windows(needle.len())
            .any(|w| w.iter().zip(needle).all(|(a, b)| a.eq_ignore_ascii_case(b)))
}

/// A readiness probe's answer: its status word, its exit code (empty when skipped), its first
/// non blank line, and its lines.
struct Probe {
    status: Vec<u8>,
    code: Vec<u8>,
    detail: Vec<u8>,
    lines: Vec<u8>,
}

impl P<'_> {
    fn catalog_dir(&self, n: &[u8]) -> Option<Vec<u8>> {
        [
            q(&[&self.d.dir, b"/catalog/", n]),
            q(&[&self.d.dir, b"/plugins/", n]),
            q(&[&self.d.root, b"/extensions/", n]),
        ]
        .into_iter()
        .find(|p| is_dir(p))
    }

    /// The catalog's extension names over both catalogs, each a folder carrying a manifest file,
    /// sorted and unique.
    fn catalog_names(&self) -> Vec<Vec<u8>> {
        let mut v: Vec<Vec<u8>> = Vec::new();
        for b in [
            q(&[&self.d.dir, b"/catalog"]),
            q(&[&self.d.dir, b"/plugins"]),
            q(&[&self.d.root, b"/extensions"]),
        ] {
            if !is_dir(&b) {
                continue;
            }
            for n in names(&b).unwrap_or_default() {
                let f = q(&[&b, b"/", &n]);
                if pkg_name_ok(&n) && is_dir(&f) && is_file(&q(&[&f, b"/manifest"])) {
                    v.push(n);
                }
            }
        }
        v.sort();
        v.dedup();
        v
    }

    /// The configured catalog lines, each its name, source, and pin, in file order, with the
    /// official schema default in front when no catalog.official line names it; a value of none
    /// turns a catalog off; a malformed name, address, or pin refuses.
    fn catalog_rows(&self, label: &[u8], sink: &mut Output) -> Result<CatalogSet, i32> {
        let mut rows: Vec<CatalogRow> = Vec::new();
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let mut official_line = false;
        let b = match conf::text(&q(&[&self.d.dir, b"/config"])) {
            None => None,
            Some(Err(_)) => {
                return Err(refuse(
                    2,
                    &q(&[label, b": cannot read the workspace configuration"]),
                    sink,
                ))
            }
            Some(Ok(b)) => Some(b),
        };
        if let Some(b) = b {
            for raw in conf::records(&b) {
                let conf::Line::Entry(k, rest) = conf::line(raw) else {
                    continue;
                };
                let Some(name) = k.strip_prefix(b"catalog.") else {
                    continue;
                };
                if name.is_empty() {
                    continue;
                }
                if !pkg_name_ok(name) {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": malformed catalog name 'catalog.",
                            name,
                            b"' ",
                            PKG_RULE,
                        ]),
                        sink,
                    ));
                }
                if seen.iter().any(|n| n == name) {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": catalog '",
                            name,
                            b"' is declared twice in the workspace configuration",
                        ]),
                        sink,
                    ));
                }
                seen.push(name.to_vec());
                if name == b"official" {
                    official_line = true;
                }
                let Some(addr) = conf::parse_val(rest) else {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": catalog.",
                            name,
                            b" is not read as a value; a quoted address takes only blanks or a comment after its closing quote",
                        ]),
                     sink));
                };
                if addr.as_slice() == b"none" {
                    continue;
                }
                if addr.is_empty() {
                    return Err(refuse(
                        1,
                        &q(&[label, b": catalog.", name, b" declares no address"]),
                        sink,
                    ));
                }
                let (source, pin) = Self::address_parts(&addr, label, sink)?;
                rows.push(CatalogRow {
                    name: name.to_vec(),
                    source,
                    pin,
                    default: false,
                });
            }
        }
        if !official_line {
            rows.insert(
                0,
                CatalogRow {
                    name: b"official".to_vec(),
                    source: crate::config::official_catalog(),
                    pin: Vec::new(),
                    default: true,
                },
            );
        }
        let official_off = official_line && !rows.iter().any(|r| r.name == b"official");
        Ok(CatalogSet { rows, official_off })
    }

    /// One catalog address split into its source and its optional trailing pin=<40 or 64 hex>
    /// commit token; any other trailing word stays part of the source.
    fn address_parts(
        addr: &[u8],
        label: &[u8],
        sink: &mut Output,
    ) -> Result<(Vec<u8>, Vec<u8>), i32> {
        let at = addr
            .iter()
            .rposition(|&c| c == b' ' || c == b'\t')
            .map(|i| i + 1)
            .unwrap_or(0);
        if let Some(pin) = addr[at..].strip_prefix(b"pin=") {
            if !matches!(pin.len(), 40 | 64) || !pin.iter().all(u8::is_ascii_hexdigit) {
                return Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": malformed catalog pin '",
                        &addr[at..],
                        b"' (pin=<a 40 or 64 hex commit>)",
                    ]),
                    sink,
                ));
            }
            let source = crate::discovery::trim(&addr[..at]);
            if source.is_empty() {
                return Err(refuse(
                    1,
                    &q(&[label, b": the catalog pin names no source"]),
                    sink,
                ));
            }
            return Ok((
                source.to_vec(),
                pin.iter().map(|c| c.to_ascii_lowercase()).collect(),
            ));
        }
        Ok((addr.to_vec(), Vec::new()))
    }

    /// A configured catalog's source in the source parser's order: a folder (read from the
    /// workspace root), a GitHub owner/repo[/subfolder]@<ref>, or a git URL; its pin, when the
    /// line carries one, is the commit the catalog fetch takes.
    fn catalog_address(
        source: &[u8],
        pin: &[u8],
        label: &[u8],
        sink: &mut Output,
    ) -> Result<Catalog, i32> {
        match source::parse(source) {
            Ok(Source::Folder(p)) => {
                if !pin.is_empty() {
                    return Err(refuse(
                        1,
                        &q(&[label, b": a local catalog folder carries no pin"]),
                     sink));
                }
                Ok(Catalog::Local(p))
            }
            Ok(Source::GitHub { path, reference }) => match git::github(&path) {
                Some((url, sub)) => Ok(Catalog::GitHub {
                    url,
                    sub,
                    reference,
                    path,
                    pin: pin.to_vec(),
                }),
                None => Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": a GitHub catalog address is owner/repo[/subfolder]@<ref>",
                    ]),
                 sink)),
            },
            Ok(Source::Git { url, reference }) => Ok(Catalog::Git {
                url,
                reference,
                pin: pin.to_vec(),
            }),
            Ok(Source::Archive { .. }) => Err(refuse(
                1,
                &q(&[
                    label,
                    b": a catalog address is a git repository or a folder, not an archive",
                ]),
             sink)),
            Ok(Source::Catalog { .. }) => Err(refuse(
                1,
                &q(&[
                    label,
                    b": a catalog address is a GitHub owner/repo[/subfolder]@<ref>, a git URL, or a folder path",
                ]),
             sink)),
            Err(e) => Err(refuse(1, &q(&[label, b": ", &e]), sink)),
        }
    }

    /// One catalog file's entries, each its extension name, its source, and its one line
    /// description, in file order.
    fn catalog_file(
        path: &[u8],
        addr: &[u8],
        label: &[u8],
        sink: &mut Output,
    ) -> Result<Vec<CatalogLine>, i32> {
        let bytes = std::fs::read(path_of(path)).map_err(|_| {
            refuse(
                2,
                &q(&[label, b": the catalog '", addr, b"' cannot be read"]),
                sink,
            )
        })?;
        Self::catalog_lines(&bytes, addr, label, sink)
    }

    /// One catalog file's bytes parsed as its entries, in file order.
    fn catalog_lines(
        bytes: &[u8],
        addr: &[u8],
        label: &[u8],
        sink: &mut Output,
    ) -> Result<Vec<CatalogLine>, i32> {
        let mut rows: Vec<CatalogLine> = Vec::new();
        for (i, raw) in crate::discovery::sh_lines(bytes).iter().enumerate() {
            let line = crate::discovery::trim(raw.strip_suffix(b"\r").unwrap_or(raw));
            if line.is_empty() || line.first() == Some(&b'#') {
                continue;
            }
            let fields: Vec<&[u8]> = line
                .split(|&c| c == b' ' || c == b'\t')
                .filter(|f| !f.is_empty())
                .collect();
            let n = i + 1;
            if fields.len() < 2 {
                return Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": the catalog '",
                        addr,
                        b"' line ",
                        n.to_string().as_bytes(),
                        b": a line is '<name> <source> [<description>]'",
                    ]),
                    sink,
                ));
            }
            let name = fields[0];
            if !pkg_name_ok(name) {
                return Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": the catalog '",
                        addr,
                        b"' line ",
                        n.to_string().as_bytes(),
                        b": malformed extension name '",
                        name,
                        b"' ",
                        PKG_RULE,
                    ]),
                    sink,
                ));
            }
            if rows.iter().any(|r| r.name == name) {
                return Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": the catalog '",
                        addr,
                        b"' names '",
                        name,
                        b"' twice",
                    ]),
                    sink,
                ));
            }
            rows.push(CatalogLine {
                name: name.to_vec(),
                source: fields[1].to_vec(),
                desc: fields[2..].join(&b" "[..]),
            });
        }
        Ok(rows)
    }

    /// One catalog entry's target: its ./<subfolder> source inside the catalog, or an outside
    /// source the install resolves as a source of its own. A name the catalog does not hold is
    /// None; a malformed line refuses naming the catalog and its line.
    #[expect(
        clippy::too_many_arguments,
        reason = "the catalog entry resolution carries the catalog root, source, name, address, origin, label and the sink"
    )]
    fn catalog_source(
        &self,
        root: &[u8],
        src: &[u8],
        name: &[u8],
        addr: &[u8],
        origin: Origin,
        label: &[u8],
        sink: &mut Output,
    ) -> Result<Target, i32> {
        let t = if let Some(sub) = src.strip_prefix(b"./") {
            let Some(found) = catalog_inside(root, sub) else {
                return Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": the catalog '",
                        addr,
                        b"' source './",
                        sub,
                        b"' leaves the catalog folder",
                    ]),
                    sink,
                ));
            };
            if !is_dir(&found) {
                return Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": the catalog '",
                        addr,
                        b"' holds no '",
                        sub,
                        b"' folder",
                    ]),
                    sink,
                ));
            }
            let Some(found) = enter(&found) else {
                return Err(refuse(
                    2,
                    &q(&[label, b": the catalog '", addr, b"' cannot be read"]),
                    sink,
                ));
            };
            match origin {
                Origin::Local => Target {
                    source: self.folder_source(&found),
                    root: found,
                    pin: Vec::new(),
                    reference: Vec::new(),
                    size: Vec::new(),
                },
                Origin::GitHub {
                    path,
                    reference,
                    commit,
                } => {
                    let mut source = q(&[&path, b"/", sub]);
                    if !reference.is_empty() {
                        source.extend_from_slice(&q(&[b"@", &reference]));
                    }
                    Target {
                        root: found,
                        source,
                        pin: commit,
                        reference: Vec::new(),
                        size: Vec::new(),
                    }
                }
                Origin::Git => {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the catalog '",
                            addr,
                            b"' source './",
                            sub,
                            b"' needs a GitHub catalog address (a git URL has no subfolder in an extension line), or an outside source",
                        ]),
                     sink))
                }
            }
        } else {
            match source::parse(src) {
                Ok(Source::Folder(_)) if matches!(origin, Origin::Local) => {}
                Ok(Source::Folder(_)) => {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the catalog '",
                            addr,
                            b"' source '",
                            src,
                            b"' is a folder; a fetched catalog's source is ./<subfolder> or an outside git, archive, or GitHub source",
                        ]),
                     sink))
                }
                Ok(Source::Catalog { .. }) => {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the catalog '",
                            addr,
                            b"' source '",
                            src,
                            b"' names another catalog; a catalog entry is ./<subfolder> or an outside source",
                        ]),
                     sink))
                }
                Ok(_) => {}
                Err(e) => return Err(refuse(1, &q(&[label, b": ", &e]), sink)),
            }
            self.resolve(src, b"", b"", label, true, sink)?
        };
        let found = base(&t.root).to_vec();
        if found != name {
            return Err(refuse(
                1,
                &q(&[
                    label,
                    b": the catalog '",
                    addr,
                    b"' names '",
                    name,
                    b"' but its source holds '",
                    &found,
                    b"'",
                ]),
                sink,
            ));
        }
        Ok(t)
    }

    /// One configured catalog entry by name: Some when the catalog holds it, None when it holds
    /// no such name.
    fn catalog_entry(
        &self,
        source: &[u8],
        pin: &[u8],
        name: &[u8],
        label: &[u8],
        sink: &mut Output,
    ) -> Result<Option<Target>, i32> {
        match Self::catalog_address(source, pin, label, sink)? {
            Catalog::Local(p) => {
                let root = if source::is_absolute(&p) {
                    p
                } else {
                    q(&[&self.d.root, b"/", &p])
                };
                if !is_dir(&root) {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the catalog folder '",
                            source,
                            b"' cannot be read",
                        ]),
                        sink,
                    ));
                }
                let Some(root) = enter(&root) else {
                    return Err(refuse(
                        2,
                        &q(&[
                            label,
                            b": the catalog folder '",
                            source,
                            b"' cannot be read",
                        ]),
                        sink,
                    ));
                };
                let file = q(&[&root, b"/catalog"]);
                if is_file(&file) {
                    let rows = Self::catalog_file(&file, source, label, sink)?;
                    let Some(line) = rows.iter().find(|l| l.name == name) else {
                        return Ok(None);
                    };
                    return self
                        .catalog_source(
                            &root,
                            &line.source,
                            name,
                            source,
                            Origin::Local,
                            label,
                            sink,
                        )
                        .map(Some);
                }
                let found = q(&[&root, b"/", name]);
                if !is_dir(&found) {
                    return Ok(None);
                }
                let Some(found) = enter(&found) else {
                    return Err(refuse(
                        2,
                        &q(&[
                            label,
                            b": the catalog folder '",
                            source,
                            b"' cannot be read",
                        ]),
                        sink,
                    ));
                };
                Ok(Some(Target {
                    source: self.folder_source(&found),
                    root: found,
                    pin: Vec::new(),
                    reference: Vec::new(),
                    size: Vec::new(),
                }))
            }
            Catalog::GitHub {
                url,
                sub,
                reference,
                path,
                pin: catalog_pin,
            } => {
                // the list is read alone at its exact commit; no tree of the repository is
                // checked out, and only the picked entry's folder is fetched below
                let list = match git::catalog_fetch(
                    &url,
                    &sub,
                    &reference,
                    &catalog_pin,
                    source,
                    &self.d.root,
                ) {
                    Ok(l) => l,
                    Err(f) => return Err(refuse(f.rc, &q(&[label, b": ", &f.stderr]), sink)),
                };
                let rows = Self::catalog_lines(&list.bytes, source, label, sink)?;
                let Some(line) = rows.iter().find(|l| l.name == name) else {
                    return Ok(None);
                };
                let t = if let Some(entry_sub) = line.source.strip_prefix(b"./") {
                    let Some(folder) = repo_folder(&sub, entry_sub) else {
                        return Err(refuse(
                            1,
                            &q(&[
                                label,
                                b": the catalog '",
                                source,
                                b"' source '",
                                &line.source,
                                b"' leaves the catalog folder",
                            ]),
                            sink,
                        ));
                    };
                    if folder.is_empty() {
                        return Err(refuse(
                            1,
                            &q(&[
                                label,
                                b": the catalog '",
                                source,
                                b"' source '",
                                &line.source,
                                b"' names no folder",
                            ]),
                            sink,
                        ));
                    }
                    let mut arg = q(&[&path, b"/", entry_sub]);
                    if !reference.is_empty() {
                        arg.extend_from_slice(&q(&[b"@", &reference]));
                    }
                    self.resolve(&arg, &list.commit, b"", label, true, sink)?
                } else {
                    self.resolve(&line.source, b"", b"", label, true, sink)?
                };
                let found = base(&t.root).to_vec();
                if found != name {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the catalog '",
                            source,
                            b"' names '",
                            name,
                            b"' but its source holds '",
                            &found,
                            b"'",
                        ]),
                        sink,
                    ));
                }
                Ok(Some(t))
            }
            Catalog::Git {
                url,
                reference,
                pin: catalog_pin,
            } => {
                let list = match git::catalog_fetch(
                    &url,
                    b"",
                    &reference,
                    &catalog_pin,
                    source,
                    &self.d.root,
                ) {
                    Ok(l) => l,
                    Err(f) => return Err(refuse(f.rc, &q(&[label, b": ", &f.stderr]), sink)),
                };
                let rows = Self::catalog_lines(&list.bytes, source, label, sink)?;
                let Some(line) = rows.iter().find(|l| l.name == name) else {
                    return Ok(None);
                };
                if line.source.starts_with(b"./") {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the catalog '",
                            source,
                            b"' source '",
                            &line.source,
                            b"' needs a GitHub catalog address (a git URL has no subfolder in an extension line), or an outside source",
                        ]),
                     sink));
                }
                let t = self.resolve(&line.source, b"", b"", label, true, sink)?;
                let found = base(&t.root).to_vec();
                if found != name {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the catalog '",
                            source,
                            b"' names '",
                            name,
                            b"' but its source holds '",
                            &found,
                            b"'",
                        ]),
                        sink,
                    ));
                }
                Ok(Some(t))
            }
        }
    }

    /// A catalog name resolved to its extension tree: the local folder first, then the
    /// configured catalogs in file order; a name in more than one refuses naming the
    /// name@catalog form.
    fn resolve_catalog(
        &self,
        name: &[u8],
        catalog: &[u8],
        label: &[u8],
        sink: &mut Output,
    ) -> Result<Target, i32> {
        if catalog.is_empty() {
            if let Some(root) = self.catalog_dir(name) {
                return Ok(Target {
                    root,
                    source: name.to_vec(),
                    pin: Vec::new(),
                    reference: Vec::new(),
                    size: Vec::new(),
                });
            }
        }
        let set = self.catalog_rows(label, sink)?;
        let rows = &set.rows;
        let configured = |rows: &[CatalogRow]| -> Vec<u8> {
            if rows.is_empty() {
                b"no catalog is configured".to_vec()
            } else {
                let names: Vec<&[u8]> = rows.iter().map(|r| r.name.as_slice()).collect();
                q(&[b"the configured catalogs: ", &names.join(&b", "[..])])
            }
        };
        if !catalog.is_empty() {
            let Some(row) = rows.iter().find(|r| r.name == catalog) else {
                return Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": no catalog named '",
                        catalog,
                        b"' is configured (",
                        &configured(rows),
                        b")",
                    ]),
                    sink,
                ));
            };
            return match self.catalog_entry(&row.source, &row.pin, name, label, sink)? {
                Some(t) => Ok(t),
                None => Err(refuse(
                    1,
                    &q(&[
                        label,
                        b": the catalog '",
                        catalog,
                        b"' holds no extension '",
                        name,
                        b"'",
                    ]),
                    sink,
                )),
            };
        }
        let mut hits: Vec<(Vec<u8>, Target)> = Vec::new();
        for row in rows {
            if let Some(t) = self.catalog_entry(&row.source, &row.pin, name, label, sink)? {
                hits.push((row.name.clone(), t));
            }
        }
        if hits.len() == 1 {
            if let Some((_, t)) = hits.into_iter().next() {
                return Ok(t);
            }
            return Err(refuse(
                1,
                &q(&[
                    label,
                    b": no extension named '",
                    name,
                    b"' in the catalog (name an extension folder path, a value holding a slash, instead)",
                ]),
             sink));
        }
        if hits.is_empty() {
            let mut e = q(&[
                label,
                b": no extension named '",
                name,
                b"' in the catalog (name an extension folder path, a value holding a slash, instead",
            ]);
            if !rows.is_empty() {
                e.extend_from_slice(&q(&[b"; ", &configured(rows)]));
            }
            e.push(b')');
            return Err(refuse(1, &e, sink));
        }
        let names: Vec<&[u8]> = hits.iter().map(|(c, _)| c.as_slice()).collect();
        Err(refuse(
            1,
            &q(&[
                label,
                b": the extension '",
                name,
                b"' is in more than one catalog (",
                &names.join(&b", "[..]),
                b"); name it ",
                name,
                b"@<catalog>",
            ]),
            sink,
        ))
    }

    /// The workspace's local catalog folders as one view, the install's local-first read: the
    /// names under .contexture/catalog, then .contexture/plugins and extensions/ when the earlier
    /// folder holds none of that name; each is a folder carrying a manifest.
    fn local_view(&self) -> CatalogView {
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let mut entries: Vec<CatalogLine> = Vec::new();
        for base in [
            q(&[&self.d.dir, b"/catalog"]),
            q(&[&self.d.dir, b"/plugins"]),
            q(&[&self.d.root, b"/extensions"]),
        ] {
            if !is_dir(&base) {
                continue;
            }
            for n in names(&base).unwrap_or_default() {
                if n.first() == Some(&b'.') || seen.contains(&n) {
                    continue;
                }
                let folder = q(&[&base, b"/", &n]);
                if !is_dir(&folder) || !is_file(&q(&[&folder, b"/manifest"])) {
                    continue;
                }
                seen.push(n.clone());
                entries.push(CatalogLine {
                    name: n,
                    source: self.shown(&folder),
                    desc: Vec::new(),
                });
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        CatalogView {
            name: b"local".to_vec(),
            source: b"the workspace's local catalog folders".to_vec(),
            origin: Origin::Local,
            root: None,
            commit: Vec::new(),
            entries,
            note: Vec::new(),
            failed: false,
            default: false,
            workspace_local: true,
        }
    }

    /// One configured catalog as search reads it: the catalog file at the exact commit of its ref
    /// or pin, from the list cache keyed by the catalog source and commit, else the shared
    /// shallow blobless clone keyed by the repository source. A full checkout an install left is
    /// read too, so a held tree's readiness stays as it ships. A catalog the cache does not hold
    /// carries the reason and the act that fetches it.
    fn configured_view(
        &self,
        row: &CatalogRow,
        fetch: bool,
        label: &[u8],
        sink: &mut Output,
    ) -> Result<CatalogView, i32> {
        let mut view = CatalogView {
            name: row.name.clone(),
            source: row.source.clone(),
            origin: Origin::Local,
            root: None,
            commit: Vec::new(),
            entries: Vec::new(),
            note: Vec::new(),
            failed: false,
            default: row.default,
            workspace_local: false,
        };
        let address = Self::catalog_address(&row.source, &row.pin, label, sink)?;
        match &address {
            Catalog::Local(p) => {
                let root = if source::is_absolute(p) {
                    p.clone()
                } else {
                    q(&[&self.d.root, b"/", p])
                };
                if !is_dir(&root) {
                    view.note = q(&[b"the catalog folder cannot be read: ", &row.source]);
                    return Ok(view);
                }
                view.root = Some(root.clone());
                view.origin = Origin::Local;
                let file = q(&[&root, b"/catalog"]);
                if is_file(&file) {
                    match Self::catalog_file(&file, &row.source, label, sink) {
                        Ok(entries) => view.entries = entries,
                        Err(_) => {
                            view.note = q(&[b"its catalog file cannot be read: ", &row.source]);
                            view.failed = true;
                            view.root = None;
                            return Ok(view);
                        }
                    }
                } else {
                    let mut entries: Vec<CatalogLine> = Vec::new();
                    for n in names(&root).unwrap_or_default() {
                        if n.first() == Some(&b'.') {
                            continue;
                        }
                        let folder = q(&[&root, b"/", &n]);
                        if is_dir(&folder) && is_file(&q(&[&folder, b"/manifest"])) {
                            let source = q(&[b"./", &n]);
                            entries.push(CatalogLine {
                                name: n,
                                source,
                                desc: Vec::new(),
                            });
                        }
                    }
                    entries.sort_by(|a, b| a.name.cmp(&b.name));
                    view.entries = entries;
                }
                Ok(view)
            }
            Catalog::GitHub {
                path,
                reference,
                pin,
                ..
            } => {
                let Some(read) =
                    self.catalog_list_view(&address, &row.source, label, fetch, sink)?
                else {
                    view.note = Self::not_cached(pin);
                    return Ok(view);
                };
                view.origin = Origin::GitHub {
                    path: path.clone(),
                    reference: reference.clone(),
                    commit: read.commit.clone(),
                };
                view.commit = read.commit;
                view.entries = read.entries;
                view.root = read.root;
                Ok(view)
            }
            Catalog::Git { pin, .. } => {
                let Some(read) =
                    self.catalog_list_view(&address, &row.source, label, fetch, sink)?
                else {
                    view.note = Self::not_cached(pin);
                    return Ok(view);
                };
                view.commit = read.commit;
                view.entries = read.entries;
                view.root = read.root;
                view.origin = Origin::Git;
                Ok(view)
            }
        }
    }

    fn not_cached(pin: &[u8]) -> Vec<u8> {
        if pin.is_empty() {
            b"not cached".to_vec()
        } else {
            q(&[b"not cached at its pin ", pin])
        }
    }

    /// A fetched catalog's one catalog file at its exact commit, or the cache's copy of it; the
    /// full checkout root an install left for readiness, when one exists. Err is the refusal.
    fn catalog_list_view(
        &self,
        address: &Catalog,
        source: &[u8],
        label: &[u8],
        fetch: bool,
        sink: &mut Output,
    ) -> Result<Option<CatalogRead>, i32> {
        let (url, sub, reference, pin) = match address {
            Catalog::GitHub {
                url,
                sub,
                reference,
                pin,
                ..
            } => (
                url.as_slice(),
                sub.as_slice(),
                reference.as_slice(),
                pin.as_slice(),
            ),
            Catalog::Git {
                url,
                reference,
                pin,
            } => (
                url.as_slice(),
                b"".as_slice(),
                reference.as_slice(),
                pin.as_slice(),
            ),
            Catalog::Local(_) => return Ok(None),
        };
        let list = if fetch {
            match git::catalog_fetch(url, sub, reference, pin, source, &self.d.root) {
                Ok(l) => Some(l),
                Err(f) => return Err(refuse(f.rc, &f.stderr, sink)),
            }
        } else {
            match git::catalog_cached(url, sub, reference, pin, source, &self.d.root) {
                Ok(l) => l,
                Err(f) => return Err(refuse(f.rc, &f.stderr, sink)),
            }
        };
        if let Some(l) = list {
            let entries = Self::catalog_lines(&l.bytes, source, label, sink)?;
            let root = git::lookup(url, sub, &l.commit, &self.d.root).map(|f| f.root);
            return Ok(Some(CatalogRead {
                commit: l.commit,
                entries,
                root,
            }));
        }
        let full = if !pin.is_empty() {
            git::lookup(url, sub, pin, &self.d.root)
        } else {
            git::cached(url, sub, reference, &self.d.root)
        };
        let Some(f) = full else {
            return Ok(None);
        };
        let file = q(&[&f.root, b"/catalog"]);
        if !is_file(&file) {
            return Err(refuse(
                1,
                &q(&[
                    label,
                    b": the catalog '",
                    source,
                    b"' holds no catalog file",
                ]),
                sink,
            ));
        }
        let entries = Self::catalog_file(&file, source, label, sink)?;
        Ok(Some(CatalogRead {
            commit: f.commit,
            entries,
            root: Some(f.root),
        }))
    }

    /// The local catalog first, the configured catalogs in file order, then the official: the
    /// order the finding names. The local view is always readable; a configured catalog reads the
    /// cache, or fetches its list when the human's go names it.
    fn catalog_views(
        &self,
        label: &[u8],
        fetch: bool,
        sink: &mut Output,
    ) -> Result<Vec<CatalogView>, i32> {
        let set = self.catalog_rows(label, sink)?;
        let mut views = vec![self.local_view()];
        for row in set.rows.iter().filter(|r| r.name != b"official") {
            views.push(self.configured_view(row, fetch, label, sink)?);
        }
        if let Some(row) = set.rows.iter().find(|r| r.name == b"official") {
            views.push(self.configured_view(row, fetch, label, sink)?);
        }
        Ok(views)
    }

    /// One catalog entry resolved for search or info: its ./<subfolder> inside the catalog, or an
    /// outside source, read from the local folder or the cache; the fetch happens only when
    /// `fetch` names the act. A tree the cache does not hold carries the note that names the act.
    fn entry_view(
        &self,
        view: &CatalogView,
        line: &CatalogLine,
        fetch: bool,
        label: &[u8],
    ) -> EntryView {
        let address = if view.workspace_local {
            line.name.clone()
        } else {
            q(&[&line.name, b"@", &view.name])
        };
        let mut ev = EntryView {
            name: line.name.clone(),
            catalog: view.name.clone(),
            address,
            source: line.source.clone(),
            resolved: line.source.clone(),
            desc: line.desc.clone(),
            local: matches!(view.origin, Origin::Local),
            root: None,
            commit: Vec::new(),
            sha: Vec::new(),
            manifest: None,
            note: Vec::new(),
            failed: false,
            workspace_local: view.workspace_local,
        };
        let missing = |ev: &mut EntryView| {
            ev.note = q(&[
                b"the cache holds no '",
                &ev.name,
                b"' tree; install it with ctx extension install ",
                &ev.address,
                b" (on the human's go) to fetch its tree, or read its manifest with ctx extension info ",
                &ev.address,
                b" --fetch",
            ]);
        };
        if let Some(sub) = line.source.strip_prefix(b"./") {
            // a git URL catalog keeps no subfolder in an extension line, held tree or not
            if matches!(view.origin, Origin::Git) {
                ev.note = b"a git URL catalog holds no subfolder in an extension line; add the folder as an outside source".to_vec();
                return ev;
            }
            match &view.origin {
                Origin::GitHub {
                    path, reference, ..
                } => {
                    let Some((url, cat_sub)) = git::github(path) else {
                        ev.note =
                            b"a GitHub catalog address is owner/repo[/subfolder]@<ref>".to_vec();
                        return ev;
                    };
                    let mut source_key = q(&[path, b"/", sub]);
                    if !reference.is_empty() {
                        source_key.extend_from_slice(&q(&[b"@", reference]));
                    }
                    ev.commit = view.commit.clone();
                    ev.resolved = source_key.clone();
                    if let Some(root) = view.root.as_ref() {
                        // a full checkout an older install left is read for readiness
                        let Some(folder) = catalog_inside(root, sub) else {
                            ev.note = q(&[
                                label,
                                b": the catalog source './",
                                sub,
                                b"' leaves the catalog folder",
                            ]);
                            return ev;
                        };
                        if !is_dir(&folder) {
                            ev.note = q(&[label, b": the catalog holds no '", sub, b"' folder"]);
                            return ev;
                        }
                        ev.root = Some(folder);
                    } else if let Some(f) =
                        git::picked_lookup(&source_key, &view.commit, base(sub), &self.d.root)
                    {
                        ev.root = Some(f.root);
                    } else if fetch {
                        // info --fetch reads only the entry's manifest at the exact list
                        // commit, from the shared clone: no tree and no other file
                        let Some(folder) = repo_folder(&cat_sub, sub) else {
                            ev.note = q(&[
                                label,
                                b": the catalog source './",
                                sub,
                                b"' leaves the catalog folder",
                            ]);
                            return ev;
                        };
                        match git::manifest_at(
                            &url,
                            &folder,
                            b"",
                            &view.commit,
                            &line.name,
                            &source_key,
                            &self.d.root,
                        ) {
                            Ok((bytes, commit)) => {
                                ev.commit = commit;
                                match manifest_bytes(&bytes) {
                                    Ok(m) => ev.manifest = Some(m),
                                    Err(e) => ev.note = q(&[b"malformed extension manifest: ", &e]),
                                }
                                return ev;
                            }
                            Err(f) => {
                                ev.note = f.stderr;
                                ev.failed = f.rc == 2;
                                return ev;
                            }
                        }
                    } else {
                        missing(&mut ev);
                        return ev;
                    }
                }
                _ => {
                    // the workspace's local catalog folder is read directly
                    let Some(root) = view.root.as_ref() else {
                        missing(&mut ev);
                        return ev;
                    };
                    let Some(folder) = catalog_inside(root, sub) else {
                        ev.note = q(&[
                            label,
                            b": the catalog source './",
                            sub,
                            b"' leaves the catalog folder",
                        ]);
                        return ev;
                    };
                    if !is_dir(&folder) {
                        ev.note = q(&[label, b": the catalog holds no '", sub, b"' folder"]);
                        return ev;
                    }
                    ev.root = Some(folder);
                }
            }
        } else {
            let parsed = match source::parse(&line.source) {
                Ok(s) => s,
                Err(e) => {
                    ev.note = e;
                    return ev;
                }
            };
            let (root, commit, sha, resolved) = match parsed {
                Source::Folder(p) => {
                    if !matches!(view.origin, Origin::Local) {
                        ev.note = b"a fetched catalog's source is ./<subfolder> or an outside git, archive, or GitHub source".to_vec();
                        return ev;
                    }
                    let folder = if source::is_absolute(&p) {
                        p
                    } else {
                        q(&[&self.d.root, b"/", &p])
                    };
                    if !is_dir(&folder) {
                        ev.note = q(&[b"no extension folder at ", &line.source]);
                        return ev;
                    }
                    (folder, Vec::new(), Vec::new(), line.source.clone())
                }
                Source::Archive { url, sha } => {
                    let found = if !sha.is_empty() {
                        cache::lookup(&url, &sha, &self.d.root)
                    } else {
                        cache::cached(&url, &self.d.root)
                    };
                    let found = match found {
                        Some(f) => Some(f),
                        None if fetch => match cache::archive(&url, &sha, &self.d.root) {
                            Ok(f) => Some(f),
                            Err(f) => {
                                ev.note = f.stderr;
                                ev.failed = f.rc == 2;
                                return ev;
                            }
                        },
                        None => None,
                    };
                    match found {
                        Some(f) => (f.root, Vec::new(), f.pin, url),
                        None => {
                            missing(&mut ev);
                            return ev;
                        }
                    }
                }
                Source::Git { url, reference } => {
                    let at_commit = !reference.is_empty()
                        && matches!(reference.len(), 40 | 64)
                        && reference.iter().all(u8::is_ascii_hexdigit);
                    let found = if at_commit {
                        git::lookup(&url, b"", &reference, &self.d.root)
                    } else {
                        git::cached(&url, b"", &reference, &self.d.root)
                    };
                    let found = match found {
                        Some(f) => Some(f),
                        None if fetch => {
                            match git::fetch(&url, b"", &reference, b"", &self.d.root) {
                                Ok(f) => Some(f),
                                Err(f) => {
                                    ev.note = f.stderr;
                                    ev.failed = f.rc == 2;
                                    return ev;
                                }
                            }
                        }
                        None => None,
                    };
                    match found {
                        Some(f) => (f.root, f.commit, Vec::new(), line.source.clone()),
                        None => {
                            missing(&mut ev);
                            return ev;
                        }
                    }
                }
                Source::GitHub { path, reference } => {
                    let Some((url, sub)) = git::github(&path) else {
                        ev.note = b"a GitHub source is owner/repo[/subfolder]@<ref>".to_vec();
                        return ev;
                    };
                    let at_commit = !reference.is_empty()
                        && matches!(reference.len(), 40 | 64)
                        && reference.iter().all(u8::is_ascii_hexdigit);
                    if !sub.is_empty() {
                        let source_key = line.source.clone();
                        let leaf = base(&sub);
                        let found = if at_commit {
                            git::picked_lookup(&source_key, &reference, leaf, &self.d.root)
                        } else {
                            git::picked_cached(&source_key, leaf, &self.d.root)
                        };
                        let found = match found {
                            Some(f) => Some(f),
                            None if fetch => {
                                // info --fetch reads the manifest alone at the ref or exact
                                // commit; the picked tree arrives only at install
                                match git::manifest_at(
                                    &url,
                                    &sub,
                                    &reference,
                                    b"",
                                    &line.name,
                                    &source_key,
                                    &self.d.root,
                                ) {
                                    Ok((bytes, commit)) => {
                                        ev.commit = commit;
                                        match manifest_bytes(&bytes) {
                                            Ok(m) => ev.manifest = Some(m),
                                            Err(e) => {
                                                ev.note =
                                                    q(&[b"malformed extension manifest: ", &e])
                                            }
                                        }
                                        return ev;
                                    }
                                    Err(f) => {
                                        ev.note = f.stderr;
                                        ev.failed = f.rc == 2;
                                        return ev;
                                    }
                                }
                            }
                            None => None,
                        };
                        match found {
                            Some(f) => (f.root, f.commit, Vec::new(), line.source.clone()),
                            None => {
                                missing(&mut ev);
                                return ev;
                            }
                        }
                    } else {
                        let found = if at_commit {
                            git::lookup(&url, &sub, &reference, &self.d.root)
                        } else {
                            git::cached(&url, &sub, &reference, &self.d.root)
                        };
                        let found = match found {
                            Some(f) => Some(f),
                            None if fetch => {
                                match git::fetch(&url, &sub, &reference, b"", &self.d.root) {
                                    Ok(f) => Some(f),
                                    Err(f) => {
                                        ev.note = f.stderr;
                                        ev.failed = f.rc == 2;
                                        return ev;
                                    }
                                }
                            }
                            None => None,
                        };
                        match found {
                            Some(f) => (f.root, f.commit, Vec::new(), line.source.clone()),
                            None => {
                                missing(&mut ev);
                                return ev;
                            }
                        }
                    }
                }
                Source::Catalog { .. } => {
                    ev.note =
                        b"a catalog entry is ./<subfolder> or an outside source, never another catalog"
                            .to_vec();
                    return ev;
                }
            };
            let found = base(&root).to_vec();
            if found != line.name {
                ev.note = q(&[
                    label,
                    b": the catalog names '",
                    &line.name,
                    b"' but its source holds '",
                    &found,
                    b"'",
                ]);
                return ev;
            }
            ev.root = Some(root);
            ev.commit = commit;
            ev.sha = sha;
            ev.resolved = resolved;
        }
        let Some(root) = &ev.root else {
            return ev;
        };
        let file = q(&[root, b"/manifest"]);
        match manifest(&file) {
            Ok(m) => ev.manifest = Some(m),
            Err(e) => {
                ev.note = q(&[b"malformed extension manifest: ", &e]);
                // the tree is held; the row says the manifest is unreadable rather than
                // not cached, and info's own manifest read refuses with the same error
            }
        }
        ev
    }

    /// ctx extension search [<text>]: every entry of the local catalog, the configured catalogs,
    /// and the official; readiness only for a tree the local folder or the cache holds. The local
    /// rows stay bare names, a configured row is name@<catalog>, and a name in more than one
    /// configured catalog is named with both. `--fetch` fetches the catalogs' lists (never an
    /// outside entry's tree) on the human's go; `--probe` runs a cached entry's probe.
    fn search(&self, args: &[Vec<u8>], sink: &mut Output) -> i32 {
        const USE: &[u8] =
            b" (ctx extension search [<text>] [--fetch] [--probe|--no-probe] [--json])";
        let (mut run_probe, mut noprobe, mut json, mut fetch, mut text): (
            bool,
            bool,
            bool,
            bool,
            Option<&[u8]>,
        ) = (false, false, false, false, None);
        const FLAGS: &[flags::Flag] = &[
            flags::word(b"fetch"),
            flags::word(b"probe"),
            flags::word(b"no-probe"),
            flags::word(b"json"),
        ];
        let mut rd = flags::Reader::new(FLAGS, args);
        while let Some(item) = rd.next_item() {
            match item {
                Ok(flags::Item::Flag {
                    name: b"fetch",
                    value: None,
                    ..
                }) => fetch = true,
                Ok(flags::Item::Flag {
                    name: b"probe",
                    value: None,
                    ..
                }) => run_probe = true,
                Ok(flags::Item::Flag {
                    name: b"no-probe",
                    value: None,
                    ..
                }) => noprobe = true,
                Ok(flags::Item::Flag {
                    name: b"json",
                    value: None,
                    ..
                }) => json = true,
                Ok(flags::Item::Short(s)) => {
                    return refuse(
                        1,
                        &q(&[b"extension search: unknown option '", s, b"'", USE]),
                        sink,
                    )
                }
                Ok(flags::Item::Word(w)) => {
                    if text.is_some() {
                        return refuse(
                            1,
                            &q(&[b"extension search: unexpected argument '", w, b"'", USE]),
                            sink,
                        );
                    }
                    text = Some(w);
                }
                Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                    return refuse(
                        1,
                        &q(&[b"extension search: unknown option '", raw, b"'", USE]),
                        sink,
                    )
                }
            }
        }
        if run_probe && noprobe {
            return refuse(
                1,
                b"extension search: --probe and --no-probe cannot be used together; give the one answer the human chose",
             sink);
        }
        let views = match self.catalog_views(b"extension search", fetch, sink) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let needle = text.unwrap_or_default();
        let decl = match self.decl_or(b"extension search", sink) {
            Ok(d) => d,
            Err(rc) => return rc,
        };
        let mut catalogs_json: Vec<Vec<u8>> = Vec::new();
        let mut rows_json: Vec<Vec<u8>> = Vec::new();
        let mut total = 0usize;
        let mut cached = 0usize;
        let mut unread = 0usize;
        let mut any_failed = false;
        let mut ambiguous: Vec<(Vec<u8>, Vec<Vec<u8>>)> = Vec::new();
        let mut hit_names: Vec<Vec<u8>> = Vec::new();
        for view in views.iter().skip(1) {
            for line in &view.entries {
                let held = |v: &CatalogView| {
                    !v.workspace_local && v.entries.iter().any(|e| e.name == line.name)
                };
                if views.iter().filter(|v| held(v)).count() > 1
                    && !ambiguous.iter().any(|(a, _)| *a == line.name)
                {
                    let cats: Vec<Vec<u8>> = views
                        .iter()
                        .filter(|v| held(v))
                        .map(|v| v.name.clone())
                        .collect();
                    ambiguous.push((line.name.clone(), cats));
                }
            }
        }
        let mut printed_catalog = false;
        for view in &views {
            if view.failed {
                any_failed = true;
            }
            let mut hits: Vec<SearchHit> = Vec::new();
            for line in &view.entries {
                let address = if view.workspace_local {
                    line.name.clone()
                } else {
                    q(&[&line.name, b"@", &view.name])
                };
                let searchable = q(&[
                    &line.name,
                    b" ",
                    &address,
                    b" ",
                    &view.name,
                    b" ",
                    &line.source,
                    b" ",
                    &line.desc,
                ]);
                if !needle.is_empty() && !contains_ci(&searchable, needle) {
                    continue;
                }
                let ev = self.entry_view(view, line, false, b"extension search");
                let (pr, answers) = match (&ev.root, &ev.manifest) {
                    (Some(root), Some(m)) => (
                        if run_probe {
                            Some(self.probe(&ev.name, root, m, true, sink))
                        } else {
                            Some(self.probe(&ev.name, root, m, false, sink))
                        },
                        self.needs_answers(m),
                    ),
                    (Some(_), None) => (None, Vec::new()),
                    _ => (None, Vec::new()),
                };
                let declared = Self::declared(&decl, &ev.name).is_some();
                let hit_name = ev.name.clone();
                hits.push(SearchHit {
                    ev,
                    probe: pr,
                    answers,
                    declared,
                });
                if !hit_names.contains(&hit_name) {
                    hit_names.push(hit_name);
                }
            }
            if !needle.is_empty() && hits.is_empty() && view.note.is_empty() {
                continue;
            }
            printed_catalog = true;
            let mut header = q(&[b"catalog ", &view.name, b": ", &view.source]);
            if !view.commit.is_empty() {
                header.extend_from_slice(&q(&[b" at ", &view.commit]));
            }
            if !view.note.is_empty() {
                let mut note = view.note.clone();
                if note.starts_with(b"not cached") {
                    note.extend_from_slice(
                        b"; ctx extension search --fetch fetches it, on the human's go",
                    );
                }
                header.extend_from_slice(&q(&[b" (", &note, b")"]));
                if !view.workspace_local {
                    unread += 1;
                }
            } else {
                let n = hits.len();
                header.extend_from_slice(&q(&[
                    b" (",
                    n.to_string().as_bytes(),
                    if needle.is_empty() || n == view.entries.len() {
                        b" entries)"
                    } else {
                        b" matching entries)"
                    },
                ]));
            }
            if json {
                catalogs_json.push(q(&[
                    b"{\"name\":",
                    &jq(&view.name),
                    b",\"source\":",
                    &jq(&view.source),
                    b",\"commit\":",
                    &jopt(&view.commit),
                    b",\"entries\":",
                    view.entries.len().to_string().as_bytes(),
                    b",\"matching\":",
                    hits.len().to_string().as_bytes(),
                    b",\"default\":",
                    jbool(view.default),
                    b",\"note\":",
                    &jopt(&view.note),
                    b"}",
                ]));
            } else {
                header.push(b'\n');
                out(&header, sink);
            }
            for hit in hits {
                let ev = hit.ev;
                let pr = hit.probe;
                let answers = hit.answers;
                let is_decl = hit.declared;
                total += 1;
                let cached_here = ev.root.is_some();
                if cached_here {
                    cached += 1;
                }
                let rec = self.record(&ev.name);
                let (inst, iver) = if is_file(&rec) {
                    (true, first_value(&rec_file(&rec), b"version"))
                } else {
                    (false, Vec::new())
                };
                if json {
                    let mut j = q(&[
                        b"{\"name\":",
                        &jq(&ev.name),
                        b",\"catalog\":",
                        &jq(&ev.catalog),
                        b",\"address\":",
                        &jq(&ev.address),
                        b",\"source\":",
                        &jq(&ev.source),
                        b",\"description\":",
                        &jq(&ev.desc),
                        b",\"local\":",
                        jbool(ev.local),
                        b",\"cached\":",
                        jbool(cached_here),
                        b",\"commit\":",
                        &jopt(&ev.commit),
                        b",\"sha256\":",
                        &jopt(&ev.sha),
                        b",\"installed\":",
                        jbool(inst),
                        b",\"installed_version\":",
                        &jopt(&iver),
                        b",\"declared\":",
                        jbool(is_decl),
                    ]);
                    if let Some(m) = &ev.manifest {
                        j.extend_from_slice(&q(&[
                            b",\"version\":",
                            &jq(&m.version),
                            b",\"kind\":",
                            &jq(&m.kind),
                            b",\"category\":",
                            &jopt(&m.category),
                            b",\"os\":",
                            &jlist(m.os.iter().map(Vec::as_slice)),
                            b",\"needs\":",
                            &Self::needs_json(&answers),
                            b",\"probe\":",
                        ]));
                        match &pr {
                            Some(p) => j.extend_from_slice(&q(&[
                                b"{\"status\":",
                                &jq(&p.status),
                                b",\"code\":",
                                if p.code.is_empty() {
                                    &b"null"[..]
                                } else {
                                    &p.code[..]
                                },
                                b",\"detail\":",
                                &jq(&p.detail),
                                b"}",
                            ])),
                            None => j.extend_from_slice(b"null"),
                        }
                    } else {
                        j.extend_from_slice(&q(&[b",\"note\":", &jopt(&ev.note)]));
                    }
                    j.extend_from_slice(b"}");
                    rows_json.push(j);
                    continue;
                }
                let mut o = q(&[&ev.address]);
                if ev.local {
                    o.extend_from_slice(b" [local]");
                }
                let status: Vec<u8> = if inst {
                    if iver.is_empty() {
                        b"installed".to_vec()
                    } else {
                        q(&[b"installed ", &iver])
                    }
                } else if is_decl {
                    b"declared, not installed".to_vec()
                } else {
                    b"not installed".to_vec()
                };
                if let Some(m) = &ev.manifest {
                    let cat = if m.category.is_empty() {
                        Vec::new()
                    } else {
                        q(&[b", ", &m.category])
                    };
                    o.extend_from_slice(&q(&[
                        b" (", &m.version, b", ", &m.kind, &cat, b") [", &status, b"]",
                    ]));
                    if let Some(p) = &pr {
                        o.extend_from_slice(&q(&[b" [probe: ", &p.status, b"]"]));
                    }
                } else {
                    o.extend_from_slice(&q(&[
                        b" [",
                        &status,
                        if ev.root.is_some() {
                            b"] [unreadable manifest]"
                        } else {
                            b"] [not cached]"
                        },
                    ]));
                }
                o.extend_from_slice(&q(&[b" ", &ev.source, b"\n"]));
                if !ev.desc.is_empty() {
                    o.extend_from_slice(&q(&[b"  ", &ev.desc, b"\n"]));
                }
                if let Some(m) = &ev.manifest {
                    if !m.os.is_empty() {
                        o.extend_from_slice(&q(&[b"  os: ", &m.os.join(&b" "[..]), b"\n"]));
                    }
                    Self::needs_text(&mut o, &answers);
                    if let Some(p) = &pr {
                        if p.status == b"error" {
                            let d = if p.detail.is_empty() {
                                Vec::new()
                            } else {
                                q(&[b": ", &p.detail])
                            };
                            o.extend_from_slice(&q(&[b"  probe: rc ", &p.code, &d, b"\n"]));
                        } else if !p.detail.is_empty() {
                            o.extend_from_slice(&q(&[b"  probe: ", &p.detail, b"\n"]));
                        }
                    }
                } else if !ev.note.is_empty() {
                    o.extend_from_slice(&q(&[b"  ", &ev.note, b"\n"]));
                }
                out(&o, sink);
            }
        }
        ambiguous.retain(|(n, _)| hit_names.iter().any(|h| h == n));
        if json {
            let cats: Vec<Vec<u8>> = ambiguous
                .iter()
                .map(|(n, c)| {
                    let names: Vec<&[u8]> = c.iter().map(Vec::as_slice).collect();
                    q(&[
                        b"{\"name\":",
                        &jq(n),
                        b",\"catalogs\":",
                        &jlist(names.into_iter()),
                        b"}",
                    ])
                })
                .collect();
            out(
                &q(&[
                    b"{\"catalogs\":[",
                    &catalogs_json.join(&b","[..]),
                    b"],\"extensions\":[",
                    &rows_json.join(&b","[..]),
                    b"],\"ambiguous\":[",
                    &cats.join(&b","[..]),
                    b"]}\n",
                ]),
                sink,
            );
            return if fetch && any_failed { 2 } else { 0 };
        }
        if total == 0 {
            if needle.is_empty() {
                if printed_catalog {
                    out(
                        b"search: no entry is available (the catalogs the cache holds are empty)\n",
                        sink,
                    );
                } else {
                    out(b"search: no entry is available (no local extension folder and no catalog in the cache; ctx extension search --fetch fetches the configured catalogs and the official, on the human's go)\n", sink);
                }
            } else {
                out(&q(&[b"search: no entry matches '", needle, b"'\n"]), sink);
            }
        } else {
            out(
                format!(
                    "search: {total} entries ({cached} held, {} not cached)\n",
                    total - cached
                )
                .as_bytes(),
                sink,
            );
            for (n, cats) in &ambiguous {
                let names: Vec<&[u8]> = cats.iter().map(Vec::as_slice).collect();
                out(
                    &q(&[
                        b"the extension '",
                        n,
                        b"' is in more than one catalog (",
                        &names.join(&b", "[..]),
                        b"); name it ",
                        n,
                        b"@<catalog>\n",
                    ]),
                    sink,
                );
            }
            if unread > 0 {
                out(
                    &q(&[
                        b"search: ",
                        unread.to_string().as_bytes(),
                        b" catalog(s) could not be read (the lines above name each and its act)\n",
                    ]),
                    sink,
                );
            }
        }
        if fetch && any_failed {
            2
        } else {
            0
        }
    }

    /// The first retired package.<name> line of the workspace configuration, if it holds one.
    fn legacy(&self) -> Option<Vec<u8>> {
        let b = conf::text(&q(&[&self.d.dir, b"/config"])).and_then(Result::ok)?;
        for raw in conf::records(&b) {
            if let conf::Line::Entry(k, _) = conf::line(raw) {
                if k.starts_with(b"package.") {
                    return Some(k.to_vec());
                }
            }
        }
        None
    }

    /// pkg_decl_lines: every extension line of the workspace configuration as its name and its
    /// tokens, read through the one configuration grammar (`:` or `=`, the quote forms, an inline
    /// `#` comment); an absent file is no line, an unreadable one an error.
    fn decl(&self) -> Result<Vec<Vec<Vec<u8>>>, ()> {
        let conf_file = q(&[&self.d.dir, b"/config"]);
        let b = match conf::text(&conf_file) {
            None => return Ok(Vec::new()),
            Some(Err(_)) => return Err(()),
            Some(Ok(b)) => b,
        };
        let mut rows = Vec::new();
        for raw in conf::records(&b) {
            let conf::Line::Entry(k, rest) = conf::line(raw) else {
                continue;
            };
            let Some(name) = k.strip_prefix(b"extension.") else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let Some(value) = conf::parse_val(rest) else {
                continue;
            };
            let quoted = matches!(
                conf::trim_start(rest).first().copied(),
                Some(b'"') | Some(b'\'')
            );
            let mut row = vec![name.to_vec()];
            if quoted {
                // A quoted value is one source token, so a folder holding blanks stays whole.
                row.push(value);
            } else {
                for t in value
                    .split(|&c| c == b' ' || c == b'\t')
                    .filter(|t| !t.is_empty())
                {
                    row.push(t.to_vec());
                }
            }
            rows.push(row);
        }
        Ok(rows)
    }

    /// The extension declarations, or the verb's one refusal line when the workspace configuration
    /// cannot be read through the one grammar.
    fn decl_or(&self, label: &[u8], sink: &mut Output) -> Result<Vec<Vec<Vec<u8>>>, i32> {
        self.decl().map_err(|()| {
            refuse(
                2,
                &q(&[label, b": cannot read the workspace configuration"]),
                sink,
            )
        })
    }

    fn declared(rows: &[Vec<Vec<u8>>], n: &[u8]) -> Option<usize> {
        rows.iter().position(|r| r.first().is_some_and(|x| x == n))
    }

    /// The pin a declared line carries: its pin=<hex> token, empty when none.
    fn pin_of(row: &[Vec<u8>]) -> Vec<u8> {
        row.iter()
            .skip(1)
            .find_map(|t| t.strip_prefix(b"pin=").map(|v| v.to_vec()))
            .unwrap_or_default()
    }

    /// The install record area and its records, each readable, else the refusal rc 2.
    fn records_readable(&self, label: &[u8], each: bool, sink: &mut Output) -> Result<(), i32> {
        let s = &self.state;
        if exists(s) && (!is_dir(s) || !readable(s) || !searchable(s)) {
            return Err(refuse(
                2,
                &q(&[label, b": the install record area cannot be read"]),
                sink,
            ));
        }
        if !each {
            return Ok(());
        }
        let mut recs: Vec<Vec<u8>> = names(s)
            .unwrap_or_default()
            .into_iter()
            .filter(|n| n.first() != Some(&b'.') && n.ends_with(b".files"))
            .collect();
        recs.sort();
        for n in recs {
            let f = q(&[s, b"/", &n]);
            if exists(&f) && (!is_file(&f) || !readable(&f)) {
                return Err(refuse(
                    2,
                    &q(&[
                        label,
                        b": the install record of '",
                        n.strip_suffix(b".files").unwrap_or(&n),
                        b"' cannot be read",
                    ]),
                    sink,
                ));
            }
        }
        Ok(())
    }

    fn record(&self, n: &[u8]) -> Vec<u8> {
        q(&[&self.state, b"/", n, b".files"])
    }

    /// package_kept_lines: one line per namespace whose data an uninstall kept, read from the
    /// storage core's data reader and counted through the configured driver.
    fn kept(&self) -> Vec<u8> {
        let sd = placed(&q(&[&self.d.dir, b"/storage/scripts/store-data"]));
        let sc = placed(&q(&[&self.d.dir, b"/storage/scripts/store-clear"]));
        if !is_file(&sd)
            || !searchable(&sd)
            || !is_dir(&q(&[&self.state, b"/retained"]))
            || !is_dir(&self.d.root)
            || !searchable(&self.d.root)
        {
            return Vec::new();
        }
        let mut c = Command::new(path_of(&sd));
        c.arg("--retained")
            .current_dir(path_of(&self.d.root))
            .env("PWD", path_of(&self.d.root))
            .env("CTX_STORE_WORKSPACE", path_of(&self.d.root));
        let Some((_, listing)) = answer_of(&mut c) else {
            return Vec::new();
        };
        let mut o = Vec::new();
        for line in listing
            .split(|&c| c == b'\n')
            .collect::<Vec<_>>()
            .split_last()
            .map(|(_, l)| l.to_vec())
            .unwrap_or_default()
        {
            let f: Vec<&[u8]> = line
                .split(|&c| c == b'\t')
                .filter(|w| !w.is_empty())
                .collect();
            let Some(ns) = f.first() else { continue };
            let pkg = f.get(1).copied().unwrap_or_default();
            let orig = if f.len() > 2 {
                f[2..].join(&b'\t')
            } else {
                Vec::new()
            };
            let mut cc = Command::new(path_of(&sc));
            cc.arg("count")
                .arg(path_of(ns))
                .current_dir(path_of(&self.d.root))
                .env("PWD", path_of(&self.d.root))
                .env("CTX_ROOT", path_of(&self.d.root))
                .stderr(std::process::Stdio::null());
            let n = match answer_of(&mut cc) {
                Some((0, b)) => crate::run::cmdsub(&b),
                _ => Vec::new(),
            };
            let k = match n.as_slice() {
                b"" => b"key count unknown".to_vec(),
                b"1" => b"1 key".to_vec(),
                _ => q(&[&n, b" keys"]),
            };
            let m = if orig.as_slice() == *ns {
                Vec::new()
            } else {
                q(&[b", module ", &orig])
            };
            o.extend_from_slice(&q(&[
                b"kept data ",
                ns,
                b": kept by ",
                pkg,
                &m,
                b" (",
                &k,
                b"); install ",
                pkg,
                b" again to use it, or delete it with ctx extension uninstall ",
                pkg,
                b" --delete-data\n",
            ]));
        }
        o
    }

    fn list(&self, sink: &mut Output) -> i32 {
        if let Err(rc) = self.records_readable(b"extension list", true, sink) {
            return rc;
        }
        let decl = match self.decl_or(b"extension list", sink) {
            Ok(d) => d,
            Err(rc) => return rc,
        };
        let kept = self.kept();
        let mut all: Vec<Vec<u8>> = decl.iter().filter_map(|r| r.first().cloned()).collect();
        all.extend(
            super::state_records(&self.state)
                .iter()
                .map(|f| base(f).strip_suffix(b".files").unwrap_or_default().to_vec()),
        );
        all.sort();
        all.dedup();
        if all.is_empty() {
            out(&kept, sink);
            out(
                b"extension list: no extension is declared or installed\n",
                sink,
            );
            return 0;
        }
        let (mut nd, mut ni, mut nx) = (0, 0, 0);
        for n in &all {
            let row = Self::declared(&decl, n).map(|i| &decl[i]);
            let src = row.map(|r| r.get(1).cloned().unwrap_or_else(|| b"-".to_vec()));
            let rec = self.record(n);
            if src.is_some() {
                nd += 1;
            }
            if !is_file(&rec) {
                nx += 1;
                out(&q(&[n, b": declared, not installed (drift)\n"]), sink);
                continue;
            }
            ni += 1;
            let lines = rec_file(&rec);
            let ver = first_value(&lines, b"version");
            let mut line = q(&[n, b": installed"]);
            if !ver.is_empty() {
                line.extend_from_slice(&q(&[b" ", &ver]));
            }
            match row {
                None => {
                    line.extend_from_slice(b", not declared (drift)");
                    nx += 1;
                }
                Some(r) => {
                    line.extend_from_slice(b", declared");
                    let dpin = Self::pin_of(r);
                    let rpin = first_value(&lines, b"pin");
                    if dpin != rpin {
                        line.extend_from_slice(&q(&[
                            b", the configuration pins ",
                            shown_pin(&dpin),
                            b", the record pins ",
                            shown_pin(&rpin),
                            b" (drift)",
                        ]));
                        nx += 1;
                    }
                    if dpin.is_empty() {
                        let s = r.get(1).cloned().unwrap_or_default();
                        let root = if ctx_storage::sys::root_len(&s) > 0 {
                            Some(s.clone())
                        } else if s.contains(&b'/') {
                            Some(q(&[&self.d.root, b"/", &s]))
                        } else {
                            self.catalog_dir(&s)
                        };
                        let sv = root
                            .map(|r| q(&[&r, b"/manifest"]))
                            .filter(|m| is_file(m))
                            .and_then(|m| manifest(&m).ok())
                            .map(|m| m.version)
                            .unwrap_or_default();
                        if !sv.is_empty() && !ver.is_empty() && sv != ver {
                            line.extend_from_slice(&q(&[
                                b", the declared source holds ",
                                &sv,
                                b" (drift)",
                            ]));
                            nx += 1;
                        }
                    }
                }
            }
            let mods = modules_of(&lines);
            if !mods.is_empty() {
                line.extend_from_slice(&q(&[b"; modules: ", &mods]));
            }
            let cons = containers_of(&lines);
            if !cons.is_empty() {
                line.extend_from_slice(&q(&[b"; containers: ", &cons]));
            }
            out(&q(&[&line, b"\n"]), sink);
        }
        out(&kept, sink);
        out(
            format!("extension list: {nd} declared, {ni} installed, {nx} drift\n").as_bytes(),
            sink,
        );
        0
    }

    /// ctx extension update: fetch each named extension's declared ref again, resolve its exact
    /// commit, and install the tree at that commit and subfolder, moving the extension line's pin
    /// and the install record's pin together. A tree already installed at the commit moves only a
    /// drifted configuration pin; nothing else changes.
    fn update(&self, args: &[Vec<u8>], sink: &mut Output) -> i32 {
        const USE: &[u8] = b"usage: ctx extension update <extension>... (ctx extension update --help prints its detail)";
        let mut data: Vec<u8> = Vec::new();
        let mut names: Vec<&Vec<u8>> = Vec::new();
        for arg in args {
            match flags::classify(arg) {
                flags::Kind::Flag {
                    name: b"keep-data",
                    value: None,
                } => {
                    if !data.is_empty() {
                        return refuse(1, b"extension update: --keep-data and --delete-data together; give the one answer the human chose", sink);
                    }
                    data = b"keep".to_vec();
                }
                flags::Kind::Flag {
                    name: b"delete-data",
                    value: None,
                } => {
                    if !data.is_empty() {
                        return refuse(1, b"extension update: --keep-data and --delete-data together; give the one answer the human chose", sink);
                    }
                    data = b"delete".to_vec();
                }
                _ => names.push(arg),
            }
        }
        if names.is_empty() {
            return refuse(1, USE, sink);
        }
        for arg in names {
            let name = arg.as_slice();
            if !pkg_name_ok(name) {
                return refuse(
                    1,
                    &q(&[
                        b"extension update: malformed extension name '",
                        name,
                        b"' ",
                        PKG_RULE,
                    ]),
                    sink,
                );
            }
            let decl = match self.decl_or(b"extension update", sink) {
                Ok(d) => d,
                Err(rc) => return rc,
            };
            let Some(i) = Self::declared(&decl, name) else {
                return refuse(
                    1,
                    &q(&[
                        b"extension update: the extension '",
                        name,
                        b"' is not declared; add its extension.<name> line or install it by source",
                    ]),
                    sink,
                );
            };
            let row = &decl[i];
            let src = row.get(1).cloned().unwrap_or_default();
            if src.is_empty() {
                return refuse(
                    1,
                    &q(&[
                        b"extension update: extension.",
                        name,
                        b" declares no source",
                    ]),
                    sink,
                );
            }
            let dpin = Self::pin_of(row);
            let mut line_ref = Vec::new();
            let mut aliases: Vec<Vec<u8>> = Vec::new();
            for f in &row[2.min(row.len())..] {
                if f.starts_with(b"pin=") {
                    continue;
                }
                if let Some(v) = f.strip_prefix(b"ref=") {
                    if !line_ref.is_empty() {
                        return refuse(
                            1,
                            &q(&[
                                b"extension update: extension.",
                                name,
                                b": the ref is given twice",
                            ]),
                            sink,
                        );
                    }
                    line_ref = v.to_vec();
                    continue;
                }
                if let Err(e) = as_ok(f) {
                    return refuse(
                        1,
                        &q(&[b"extension update: extension.", name, b": ", &e]),
                        sink,
                    );
                }
                aliases.push(f[5..].to_vec());
            }
            let rec = self.record(name);
            if !is_file(&rec) {
                return refuse(
                    1,
                    &q(&[
                        b"extension update: the extension '",
                        name,
                        b"' is declared but not installed; run ctx extension install ",
                        name,
                    ]),
                    sink,
                );
            }
            let lines = rec_file(&rec);
            if first_value(&lines, b"kind") == b"driver".as_slice() {
                return refuse(
                    1,
                    &q(&[
                        b"extension update: '",
                        name,
                        b"' is a driver extension; update it with ctx extension install ",
                        name,
                        b", since its install moves the record",
                    ]),
                    sink,
                );
            }
            let rpin = first_value(&lines, b"pin");
            let parsed = match source::parse(&src) {
                Ok(s) => s,
                Err(e) => {
                    return refuse(
                        1,
                        &q(&[b"extension update: extension.", name, b": ", &e]),
                        sink,
                    )
                }
            };
            let (url, sub, line_reference, archive, line_source) = match &parsed {
                Source::Git {
                    url,
                    reference: from_arg,
                } => {
                    let r = if line_ref.is_empty() {
                        from_arg.clone()
                    } else {
                        line_ref.clone()
                    };
                    (url.clone(), Vec::new(), r, false, url.clone())
                }
                Source::GitHub {
                    path,
                    reference: from_arg,
                } => {
                    if !line_ref.is_empty() {
                        return refuse(
                            1,
                            &q(&[
                                b"extension update: extension.",
                                name,
                                b": a GitHub source carries its ref after @, not as a ref= token",
                            ]),
                         sink);
                    }
                    match git::github(path) {
                        Some((url, sub)) => (
                            url,
                            sub,
                            from_arg.clone(),
                            false,
                            src.clone(),
                        ),
                        None => {
                            return refuse(
                                1,
                                b"extension update: a GitHub source is owner/repo[/subfolder]@<ref>",
                             sink)
                        }
                    }
                }
                Source::Folder(_) => {
                    return refuse(
                        1,
                        &q(&[
                            b"extension update: extension.",
                            name,
                            b": a folder source has no ref to follow; install it again with ctx extension install ./<path>",
                        ]),
                     sink)
                }
                Source::Archive { url, .. } => {
                    (url.clone(), Vec::new(), Vec::new(), true, url.clone())
                }
                Source::Catalog { .. } => {
                    return refuse(
                        1,
                        &q(&[
                            b"extension update: extension.",
                            name,
                            b": a catalog source has no ref to follow; install it again with ctx extension install ",
                            name,
                        ]),
                     sink)
                }
            };
            let (root, newpin, size) = if archive {
                match cache::archive(&url, b"", &self.d.root) {
                    Ok(f) => (
                        f.root,
                        f.pin,
                        f.length.map(archive_size).unwrap_or_default(),
                    ),
                    Err(f) => {
                        return refuse(
                            f.rc,
                            &q(&[b"extension update: extension.", name, b": ", &f.stderr]),
                            sink,
                        )
                    }
                }
            } else if !sub.is_empty() {
                match git::pick(
                    &url,
                    &sub,
                    &line_reference,
                    b"",
                    &line_source,
                    base(&sub),
                    &self.d.root,
                ) {
                    Ok(f) => (f.root, f.commit, fetch_size(f.files, f.bytes)),
                    Err(f) => {
                        return refuse(
                            f.rc,
                            &q(&[b"extension update: extension.", name, b": ", &f.stderr]),
                            sink,
                        )
                    }
                }
            } else {
                match git::fetch(&url, &sub, &line_reference, b"", &self.d.root) {
                    Ok(f) => (f.root, f.commit, Vec::new()),
                    Err(f) => {
                        return refuse(
                            f.rc,
                            &q(&[b"extension update: extension.", name, b": ", &f.stderr]),
                            sink,
                        )
                    }
                }
            };
            let found = base(&root).to_vec();
            if found != name {
                return refuse(
                    1,
                    &q(&[
                        b"extension update: extension.",
                        name,
                        b" names the extension '",
                        &found,
                        b"' at ",
                        &src,
                    ]),
                    sink,
                );
            }
            let old_pin = if !rpin.is_empty() {
                rpin.clone()
            } else {
                match &parsed {
                    Source::Archive { sha, .. } => sha.clone(),
                    _ => Vec::new(),
                }
            };
            let cached = if archive {
                cache::lookup(&url, &old_pin, &self.d.root).map(|f| f.root)
            } else if !sub.is_empty() {
                if old_pin.is_empty() {
                    git::picked_cached(&line_source, base(&sub), &self.d.root).map(|f| f.root)
                } else {
                    git::picked_lookup(&line_source, &old_pin, base(&sub), &self.d.root)
                        .map(|f| f.root)
                }
            } else {
                git::lookup(&url, &sub, &old_pin, &self.d.root).map(|f| f.root)
            };
            let cached = cached.map(|root| decls::read(&root));
            let (old, full) = match cached {
                Some(d) if d.complete => (Some(d), true),
                _ => (self.installed_decls(name, sink), false),
            };
            let new = decls::read(&root);
            self.preview(
                b"extension update",
                name,
                &line_source,
                &new,
                old.as_ref().map(|d| (d, full)),
                &size,
                sink,
            );
            if rpin == newpin && dpin == newpin {
                out(
                    &q(&[
                        b"extension update: ",
                        name,
                        b": up to date at ",
                        &newpin,
                        b"\n",
                    ]),
                    sink,
                );
                continue;
            }
            let (line, _) = self.declared_line(name, &line_source, &newpin, &line_reference);
            let key = q(&[b"extension.", name]);
            if rpin == newpin {
                if crate::config::writer::write(
                    &self.d.dir,
                    &key,
                    crate::config::writer::Mode::Raw(&line),
                    ctx_storage::LOCK_WAIT,
                    sink,
                ) != 0
                {
                    return refuse(
                        2,
                        &q(&[
                            b"extension update: ",
                            name,
                            b": the pin moved, but the workspace configuration's extension.",
                            name,
                            b" line could not be written",
                        ]),
                        sink,
                    );
                }
                let at = if archive {
                    b"that content".as_slice()
                } else {
                    b"that commit".as_slice()
                };
                out(
                    &q(&[
                        b"extension update: ",
                        name,
                        b": the pin moved to ",
                        &newpin,
                        b" (the installed tree is at ",
                        at,
                        b")\n",
                    ]),
                    sink,
                );
                continue;
            }
            let run = Answers {
                old: Vec::new(),
                dcfg: Vec::new(),
                pin: newpin.clone(),
            };
            std::env::set_var("CTX_PACKAGE_QUIET", "1");
            let rc = self.exec(b"install", &root, &aliases.join(&b' '), &data, &run, sink);
            std::env::remove_var("CTX_PACKAGE_QUIET");
            if rc != 0 {
                return rc;
            }
            if crate::config::writer::write(
                &self.d.dir,
                &key,
                crate::config::writer::Mode::Raw(&line),
                ctx_storage::LOCK_WAIT,
                sink,
            ) != 0
            {
                return refuse(
                    2,
                    &q(&[
                        b"extension update: ",
                        name,
                        b": installed, but the workspace configuration's extension.",
                        name,
                        b" line could not be written",
                    ]),
                    sink,
                );
            }
            out(
                &q(&[
                    b"extension update: ",
                    name,
                    b": updated to ",
                    &newpin,
                    b"\n",
                ]),
                sink,
            );
        }
        0
    }

    /// Every declared need resolved against this machine; the catalog and info answers carry
    /// the list, and install refuses from the same answers.
    fn needs_answers(&self, m: &Manifest) -> Vec<Answer> {
        let tmp = self.d.tmp();
        let _ = mkdir_p(&tmp);
        needs::resolve(&m.needs, &tmp)
    }

    fn needs_text(o: &mut Vec<u8>, answers: &[Answer]) {
        for a in answers {
            o.extend_from_slice(&q(&[b"  needs: ", &a.program]));
            if let Some(r) = &a.range {
                o.extend_from_slice(&q(&[b" ", r]));
            }
            match &a.found {
                Some(f) => o.extend_from_slice(&q(&[
                    b" (found ",
                    f,
                    b", ",
                    if a.met { &b"met"[..] } else { b"unmet" },
                    b")",
                ])),
                None => o.extend_from_slice(&q(&[
                    b" (",
                    if a.met { &b"met"[..] } else { b"unmet" },
                    b")",
                ])),
            }
            o.push(b'\n');
        }
    }

    fn needs_json(answers: &[Answer]) -> Vec<u8> {
        let rows: Vec<Vec<u8>> = answers.iter().map(needs::json).collect();
        q(&[b"[", &rows.join(&b","[..]), b"]"])
    }

    /// The extension's declared # probe: program run from the workspace root with stdin from the
    /// null device and both streams captured, no bound; an extension declaring none reads ready,
    /// and a declared probe reads not run unless the caller opts in.
    fn probe(&self, name: &[u8], pkg: &[u8], m: &Manifest, run: bool, sink: &mut Output) -> Probe {
        let p = |s: &[u8], c: &[u8], d: &[u8], l: &[u8]| Probe {
            status: s.to_vec(),
            code: c.to_vec(),
            detail: d.to_vec(),
            lines: l.to_vec(),
        };
        if m.probe.is_empty() {
            return p(b"ready", b"0", b"", b"");
        }
        if !run {
            return p(b"not run", b"", b"", b"");
        }
        let tmp = self.d.tmp();
        let pid = std::process::id().to_string();
        let mut cap = None;
        if mkdir_p(&tmp) && is_dir(&tmp) && writable(&tmp) {
            cap = mktemp(&q(&[&tmp, b"/pkg-probe.", pid.as_bytes(), b"."]));
        }
        if cap.is_none() {
            let t = ctx_storage::sys::env_bytes("TMPDIR");
            let t = if t.is_empty() { b"/tmp".to_vec() } else { t };
            cap = mktemp(&q(&[&t, b"/pkg-probe.", pid.as_bytes(), b"."]));
        }
        let Some((cp, f)) = cap else {
            let d = b"cannot create probe capture file";
            return p(b"error", b"2", d, d);
        };
        let root = &self.d.root;
        let rc = if is_dir(root) && searchable(root) {
            let setup = |c: &mut Command| {
                for v in super::NOT_A_PACKAGE_HOOKS {
                    c.env_remove(v);
                }
                c.env_remove("CTX_MODULE")
                    .env_remove("CTX_MODULE_DIR")
                    .current_dir(path_of(root))
                    .env("PWD", path_of(root))
                    .env("CTX_ROOT", path_of(root))
                    .env("CTX_BIN", path_of(&self.d.ctx_bin()))
                    .env("CTX_EXTENSION_NAME", path_of(name))
                    .env("CTX_EXTENSION_ROOT", path_of(pkg))
                    .env("CTX_EXTENSION_VERSION", path_of(&m.version))
                    .env("LC_ALL", "C");
            };
            captured(super::probe_part(pkg, &m.probe, &setup), &f, sink)
        } else {
            2
        };
        drop(f);
        let b = std::fs::read(path_of(&cp)).unwrap_or_default();
        let _ = std::fs::remove_file(path_of(&cp));
        let mut recs: Vec<&[u8]> = b.split(|&c| c == b'\n').collect();
        if recs.last().is_some_and(|l| l.is_empty()) {
            recs.pop();
        }
        let strip = |r: &[u8]| r.strip_suffix(b"\r").unwrap_or(r).to_vec();
        let lines = crate::run::cmdsub(
            &recs
                .iter()
                .map(|r| strip(r))
                .collect::<Vec<_>>()
                .join(&b'\n'),
        );
        let detail = recs
            .iter()
            .find(|r| r.iter().any(|&c| !crate::discovery::space(c)))
            .map(|r| crate::run::cmdsub(&strip(r)))
            .unwrap_or_default();
        let status: &[u8] = match rc {
            0 => b"ready",
            1 => b"unmet",
            3 => b"partial",
            _ => b"error",
        };
        p(status, rc.to_string().as_bytes(), &detail, &lines)
    }

    /// ctx extension catalog: the bare form lists the local catalog folder's extensions; the
    /// sub-verbs manage the configured catalogs (add, remove, list, update).
    fn catalog(&self, args: &[Vec<u8>], sink: &mut Output) -> i32 {
        let Some(first) = args.first().map(Vec::as_slice) else {
            return self.catalog_listing(&[], sink);
        };
        if is_help(first) {
            if args.len() > 1 {
                return refuse(
                    1,
                    b"extension catalog: --help takes no argument; ctx extension catalog <sub-verb> --help prints one sub-verb's detail",
                 sink);
            }
            out(CATALOG_HELP, sink);
            return 0;
        }
        match first {
            b"help" => {
                if args.len() > 1 {
                    return refuse(
                        1,
                        b"extension catalog help: takes no argument (catalog add, list, remove, update)",
                     sink);
                }
                out(CATALOG_HELP, sink);
                0
            }
            b"add" => self.catalog_add(&args[1..], sink),
            b"remove" => self.catalog_remove(&args[1..], sink),
            b"list" => {
                if args.len() == 2 && is_help(&args[1]) {
                    out(CATALOG_LIST_HELP, sink);
                    return 0;
                }
                if args.len() > 1 {
                    return refuse(
                        1,
                        b"extension catalog list: takes no argument (ctx extension catalog list --help prints its detail)",
                     sink);
                }
                self.catalog_list(sink)
            }
            b"update" => self.catalog_update(&args[1..], sink),
            _ => self.catalog_listing(args, sink),
        }
    }

    /// ctx extension catalog add <name> <address>: write the catalog.<name> line.
    fn catalog_add(&self, args: &[Vec<u8>], sink: &mut Output) -> i32 {
        const USE: &[u8] = b"usage: ctx extension catalog add <name> <address> (ctx extension catalog add --help prints its detail)";
        if args.len() == 1 && is_help(&args[0]) {
            out(ADD_HELP, sink);
            return 0;
        }
        let [name, addr] = args else {
            return refuse(1, USE, sink);
        };
        if !pkg_name_ok(name) {
            return refuse(
                1,
                &q(&[
                    b"extension catalog add: malformed catalog name '",
                    name,
                    b"' ",
                    PKG_RULE,
                ]),
                sink,
            );
        }
        if addr.as_slice() == b"none" {
            return refuse(
                1,
                b"extension catalog add: none turns a catalog off; remove it with ctx extension catalog remove <name>",
             sink);
        }
        let (source, pin) = match Self::address_parts(addr, b"extension catalog add", sink) {
            Ok(p) => p,
            Err(rc) => return rc,
        };
        match Self::catalog_address(&source, &pin, b"extension catalog add", sink) {
            Ok(Catalog::Local(p)) => {
                let root = if source::is_absolute(&p) {
                    p
                } else {
                    q(&[&self.d.root, b"/", &p])
                };
                if !is_dir(&root) {
                    return refuse(
                        1,
                        &q(&[
                            b"extension catalog add: the catalog folder '",
                            &source,
                            b"' cannot be read",
                        ]),
                        sink,
                    );
                }
            }
            Ok(_) => {}
            Err(rc) => return rc,
        }
        if crate::config::writer::write(
            &self.d.dir,
            &q(&[b"catalog.", name]),
            crate::config::writer::Mode::Set(addr),
            ctx_storage::LOCK_WAIT,
            sink,
        ) != 0
        {
            return refuse(
                2,
                &q(&[
                    b"extension catalog add: the workspace configuration's catalog.",
                    name,
                    b" line could not be written",
                ]),
                sink,
            );
        }
        out(&q(&[b"catalog ", name, b": ", addr, b"\n"]), sink);
        0
    }

    /// ctx extension catalog remove <name>: unset an ordinary catalog's line; the official
    /// catalog turns off with catalog.official: none, since the default would return otherwise.
    fn catalog_remove(&self, args: &[Vec<u8>], sink: &mut Output) -> i32 {
        const USE: &[u8] = b"usage: ctx extension catalog remove <name> (ctx extension catalog remove --help prints its detail)";
        if args.len() == 1 && is_help(&args[0]) {
            out(REMOVE_HELP, sink);
            return 0;
        }
        let [name] = args else {
            return refuse(1, USE, sink);
        };
        if !pkg_name_ok(name) {
            return refuse(
                1,
                &q(&[
                    b"extension catalog remove: malformed catalog name '",
                    name,
                    b"' ",
                    PKG_RULE,
                ]),
                sink,
            );
        }
        let label = b"extension catalog remove";
        let set = match self.catalog_rows(label, sink) {
            Ok(s) => s,
            Err(rc) => return rc,
        };
        let key = q(&[b"catalog.", name]);
        if name == b"official" {
            if set.official_off {
                out(
                    b"catalog official: already off (catalog.official: none)\n",
                    sink,
                );
                return 0;
            }
            if crate::config::writer::write(
                &self.d.dir,
                &key,
                crate::config::writer::Mode::Set(b"none"),
                ctx_storage::LOCK_WAIT,
                sink,
            ) != 0
            {
                return refuse(
                    2,
                    b"extension catalog remove: the workspace configuration's catalog.official line could not be written",
                 sink);
            }
            out(b"catalog official: off (catalog.official: none)\n", sink);
            return 0;
        }
        if !set.rows.iter().any(|r| r.name == name.as_slice()) {
            return refuse(
                1,
                &q(&[label, b": no catalog named '", name, b"' is configured"]),
                sink,
            );
        }
        if crate::config::writer::write(
            &self.d.dir,
            &key,
            crate::config::writer::Mode::Unset,
            ctx_storage::LOCK_WAIT,
            sink,
        ) != 0
        {
            return refuse(
                2,
                &q(&[
                    b"extension catalog remove: the workspace configuration's catalog.",
                    name,
                    b" line could not be removed",
                ]),
                sink,
            );
        }
        out(
            &q(&[
                b"catalog ",
                name,
                b": removed (installed extensions stay installed)\n",
            ]),
            sink,
        );
        0
    }

    /// ctx extension catalog list: the configured catalogs in file order.
    fn catalog_list(&self, sink: &mut Output) -> i32 {
        let set = match self.catalog_rows(b"extension catalog list", sink) {
            Ok(s) => s,
            Err(rc) => return rc,
        };
        for row in &set.rows {
            let mut line = q(&[b"catalog ", &row.name, b": ", &row.source]);
            if !row.pin.is_empty() {
                line.extend_from_slice(&q(&[b" pin=", &row.pin]));
            }
            if row.default {
                line.extend_from_slice(b" (default)");
            }
            line.push(b'\n');
            out(&line, sink);
        }
        if set.official_off {
            out(b"catalog official: off (catalog.official: none)\n", sink);
        }
        out(
            format!("catalog list: {} configured\n", set.rows.len()).as_bytes(),
            sink,
        );
        0
    }

    /// ctx extension catalog update <name>...: resolve each catalog's ref to its commit, pin a
    /// line that has no pin, and move a pin the ref moved past; installed extensions stay.
    fn catalog_update(&self, args: &[Vec<u8>], sink: &mut Output) -> i32 {
        const USE: &[u8] = b"usage: ctx extension catalog update <name>... (ctx extension catalog update --help prints its detail)";
        if args.len() == 1 && is_help(&args[0]) {
            out(CATALOG_UPDATE_HELP, sink);
            return 0;
        }
        if args.is_empty() {
            return refuse(1, USE, sink);
        }
        for arg in args {
            let name = arg.as_slice();
            if !pkg_name_ok(name) {
                return refuse(
                    1,
                    &q(&[
                        b"extension catalog update: malformed catalog name '",
                        name,
                        b"' ",
                        PKG_RULE,
                    ]),
                    sink,
                );
            }
            let label = b"extension catalog update";
            let set = match self.catalog_rows(label, sink) {
                Ok(s) => s,
                Err(rc) => return rc,
            };
            let Some(row) = set.rows.iter().find(|r| r.name == name) else {
                if name == b"official" && set.official_off {
                    return refuse(
                        1,
                        b"extension catalog update: the official catalog is off (catalog.official: none); add it with ctx extension catalog add official <address>",
                     sink);
                }
                let names: Vec<&[u8]> = set.rows.iter().map(|r| r.name.as_slice()).collect();
                let configured = if names.is_empty() {
                    b"no catalog is configured".to_vec()
                } else {
                    q(&[b"the configured catalogs: ", &names.join(&b", "[..])])
                };
                return refuse(
                    1,
                    &q(&[
                        label,
                        b": no catalog named '",
                        name,
                        b"' is configured (",
                        &configured,
                        b")",
                    ]),
                    sink,
                );
            };
            let (url, sub, reference) =
                match Self::catalog_address(&row.source, &row.pin, label, sink) {
                    Ok(Catalog::Local(_)) => {
                        return refuse(
                            1,
                            &q(&[
                                label,
                                b": the catalog '",
                                name,
                                b"' is a local folder; a folder has no commit to move",
                            ]),
                            sink,
                        )
                    }
                    Ok(Catalog::GitHub {
                        url,
                        sub,
                        reference,
                        ..
                    }) => (url, sub, reference),
                    Ok(Catalog::Git { url, reference, .. }) => (url, Vec::new(), reference),
                    Err(rc) => return rc,
                };
            let f = match git::fetch(&url, &sub, &reference, b"", &self.d.root) {
                Ok(f) => f,
                Err(f) => return refuse(f.rc, &q(&[label, b": ", &f.stderr]), sink),
            };
            if row.pin == f.commit {
                out(
                    &q(&[b"catalog ", name, b": up to date at ", &f.commit, b"\n"]),
                    sink,
                );
                continue;
            }
            let line = q(&[&row.source, b" pin=", &f.commit]);
            if crate::config::writer::write(
                &self.d.dir,
                &q(&[b"catalog.", name]),
                crate::config::writer::Mode::Set(&line),
                ctx_storage::LOCK_WAIT,
                sink,
            ) != 0
            {
                return refuse(
                    2,
                    &q(&[
                        b"extension catalog update: the workspace configuration's catalog.",
                        name,
                        b" line could not be written",
                    ]),
                    sink,
                );
            }
            if row.pin.is_empty() {
                out(
                    &q(&[b"catalog ", name, b": pinned to ", &f.commit, b"\n"]),
                    sink,
                );
            } else {
                out(
                    &q(&[
                        b"catalog ",
                        name,
                        b": the pin moved to ",
                        &f.commit,
                        b" (was ",
                        &row.pin,
                        b")\n",
                    ]),
                    sink,
                );
            }
        }
        0
    }

    fn catalog_listing(&self, args: &[Vec<u8>], sink: &mut Output) -> i32 {
        const USE: &[u8] = b" (ctx extension catalog [--names] [--probe|--no-probe] [--json])";
        let (mut names_only, mut run_probe, mut noprobe, mut json) = (false, false, false, false);
        const FLAGS: &[flags::Flag] = &[
            flags::word(b"names"),
            flags::word(b"probe"),
            flags::word(b"no-probe"),
            flags::word(b"json"),
        ];
        let mut rd = flags::Reader::new(FLAGS, args);
        while let Some(item) = rd.next_item() {
            match item {
                Ok(flags::Item::Flag {
                    name: b"names",
                    value: None,
                    ..
                }) => names_only = true,
                Ok(flags::Item::Flag {
                    name: b"probe",
                    value: None,
                    ..
                }) => run_probe = true,
                Ok(flags::Item::Flag {
                    name: b"no-probe",
                    value: None,
                    ..
                }) => noprobe = true,
                Ok(flags::Item::Flag {
                    name: b"json",
                    value: None,
                    ..
                }) => json = true,
                Ok(flags::Item::Short(s)) => {
                    return refuse(
                        1,
                        &q(&[b"extension catalog: unknown option '", s, b"'", USE]),
                        sink,
                    )
                }
                Ok(flags::Item::Word(w)) => {
                    return refuse(
                        1,
                        &q(&[b"extension catalog: unexpected argument '", w, b"'", USE]),
                        sink,
                    )
                }
                Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                    return refuse(
                        1,
                        &q(&[b"extension catalog: unknown option '", raw, b"'", USE]),
                        sink,
                    )
                }
            }
        }
        if run_probe && noprobe {
            return refuse(1, b"extension catalog: --probe and --no-probe cannot be used together; give the one answer the human chose", sink);
        }
        if names_only && json {
            return refuse(
                1,
                b"extension catalog: --names and --json cannot be used together",
                sink,
            );
        }
        if names_only && run_probe {
            return refuse(
                1,
                b"extension catalog: --names runs no probe; --probe cannot be used with it",
                sink,
            );
        }
        let mut decl = Vec::new();
        if !names_only {
            if let Err(rc) = self.records_readable(b"extension catalog", true, sink) {
                return rc;
            }
            decl = match self.decl_or(b"extension catalog", sink) {
                Ok(d) => d,
                Err(rc) => return rc,
            };
        }
        let cand = self.catalog_names();
        let parsed = |n: &[u8], sink: &mut Output| -> Option<(Vec<u8>, Manifest)> {
            let pkg = self.catalog_dir(n)?;
            match manifest(&q(&[&pkg, b"/manifest"])) {
                Ok(m) => Some((pkg, m)),
                Err(e) => {
                    sink.err(&q(&[
                        b"ctx: extension catalog: skipping '",
                        n,
                        b"': ",
                        &e,
                        b"\n",
                    ]));
                    None
                }
            }
        };
        if names_only {
            for n in &cand {
                if parsed(n, sink).is_some() {
                    out(&q(&[n, b"\n"]), sink);
                }
            }
            return 0;
        }
        let (mut count, mut inst_count, mut ready, mut partial, mut unmet, mut notrun, mut errs) =
            (0, 0, 0, 0, 0, 0, 0);
        let mut rows: Vec<Vec<u8>> = Vec::new();
        for n in &cand {
            let Some((pkg, m)) = parsed(n, sink) else {
                continue;
            };
            count += 1;
            let rec = self.record(n);
            let (inst, iver) = if is_file(&rec) {
                inst_count += 1;
                (true, first_value(&rec_file(&rec), b"version"))
            } else {
                (false, Vec::new())
            };
            let is_decl = Self::declared(&decl, n).is_some();
            let pr = self.probe(n, &pkg, &m, run_probe, sink);
            let answers = self.needs_answers(&m);
            match pr.status.as_slice() {
                b"ready" => ready += 1,
                b"partial" => partial += 1,
                b"unmet" => unmet += 1,
                b"not run" => notrun += 1,
                b"error" => errs += 1,
                _ => {}
            }
            let pitch = if m.pitch.is_empty() {
                m.summary.clone()
            } else {
                m.pitch.clone()
            };
            if json {
                rows.push(q(&[
                    b"{\"name\":",
                    &jq(n),
                    b",\"version\":",
                    &jq(&m.version),
                    b",\"kind\":",
                    &jq(&m.kind),
                    b",\"driver\":",
                    &jopt(&m.driver),
                    b",\"category\":",
                    &jopt(&m.category),
                    b",\"summary\":",
                    &jq(&m.summary),
                    b",\"pitch\":",
                    &jq(&pitch),
                    b",\"when\":",
                    &jopt(&m.when),
                    b",\"os\":",
                    &jlist(m.os.iter().map(Vec::as_slice)),
                    b",\"needs\":",
                    &Self::needs_json(&answers),
                    b",\"tags\":",
                    &jlist(m.tags.split(|&c| c == b' ')),
                    b",\"installed\":",
                    jbool(inst),
                    b",\"installed_version\":",
                    &jopt(&iver),
                    b",\"declared\":",
                    jbool(is_decl),
                    b",\"probe\":{\"status\":",
                    &jq(&pr.status),
                    b",\"code\":",
                    if pr.code.is_empty() {
                        &b"null"[..]
                    } else {
                        &pr.code[..]
                    },
                    b",\"detail\":",
                    &jq(&pr.detail),
                    b"}}",
                ]));
                continue;
            }
            let st = if inst {
                if iver.is_empty() {
                    b"installed".to_vec()
                } else {
                    q(&[b"installed ", &iver])
                }
            } else if is_decl {
                b"declared, not installed".to_vec()
            } else {
                b"not installed".to_vec()
            };
            let cat = if m.category.is_empty() {
                Vec::new()
            } else {
                q(&[b", ", &m.category])
            };
            let mut o = q(&[
                n,
                b" (",
                &m.version,
                b", ",
                &m.kind,
                &cat,
                b") [",
                &st,
                b"] [probe: ",
                &pr.status,
                b"]\n  ",
                &pitch,
                b"\n",
            ]);
            if !m.os.is_empty() {
                o.extend_from_slice(&q(&[b"  os: ", &m.os.join(&b" "[..]), b"\n"]));
            }
            Self::needs_text(&mut o, &answers);
            if pr.status == b"error" {
                let d = if pr.detail.is_empty() {
                    Vec::new()
                } else {
                    q(&[b": ", &pr.detail])
                };
                o.extend_from_slice(&q(&[b"  probe: rc ", &pr.code, &d, b"\n"]));
            } else if !pr.detail.is_empty() {
                o.extend_from_slice(&q(&[b"  probe: ", &pr.detail, b"\n"]));
            }
            out(&o, sink);
        }
        if json {
            out(
                &q(&[b"{\"extensions\":[", &rows.join(&b","[..]), b"]}\n"]),
                sink,
            );
            return 0;
        }
        if count == 0 {
            out(b"extension catalog: no catalog extensions found (.contexture/catalog/ and extensions/ hold none)\n", sink);
        } else {
            let nr = if notrun == 0 {
                String::new()
            } else {
                format!(", {notrun} not run")
            };
            let e = if errs == 0 {
                String::new()
            } else {
                format!(", {errs} error")
            };
            out(format!("extension catalog: {count} extensions ({inst_count} installed, {ready} ready, {partial} partial, {unmet} unmet{nr}{e})\n").as_bytes(), sink);
        }
        0
    }

    fn info(&self, args: &[Vec<u8>], sink: &mut Output) -> i32 {
        const USE: &[u8] =
            b" (ctx extension info <extension> [--fetch] [--probe|--no-probe] [--json])";
        let (mut run_probe, mut noprobe, mut json, mut fetch, mut target): (
            bool,
            bool,
            bool,
            bool,
            Option<&[u8]>,
        ) = (false, false, false, false, None);
        const FLAGS: &[flags::Flag] = &[
            flags::word(b"fetch"),
            flags::word(b"probe"),
            flags::word(b"no-probe"),
            flags::word(b"json"),
        ];
        let mut rd = flags::Reader::new(FLAGS, args);
        while let Some(item) = rd.next_item() {
            match item {
                Ok(flags::Item::Flag {
                    name: b"fetch",
                    value: None,
                    ..
                }) => fetch = true,
                Ok(flags::Item::Flag {
                    name: b"probe",
                    value: None,
                    ..
                }) => run_probe = true,
                Ok(flags::Item::Flag {
                    name: b"no-probe",
                    value: None,
                    ..
                }) => noprobe = true,
                Ok(flags::Item::Flag {
                    name: b"json",
                    value: None,
                    ..
                }) => json = true,
                Ok(flags::Item::Short(s)) => {
                    return refuse(
                        1,
                        &q(&[b"extension info: unknown option '", s, b"'", USE]),
                        sink,
                    )
                }
                Ok(flags::Item::Word(w)) => {
                    if target.is_some() {
                        return refuse(
                            1,
                            &q(&[b"extension info: unexpected argument '", w, b"'", USE]),
                            sink,
                        );
                    }
                    target = Some(w);
                }
                Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                    return refuse(
                        1,
                        &q(&[b"extension info: unknown option '", raw, b"'", USE]),
                        sink,
                    )
                }
            }
        }
        if run_probe && noprobe {
            return refuse(1, b"extension info: --probe and --no-probe cannot be used together; give the one answer the human chose", sink);
        }
        let Some(t) = target else {
            return refuse(
                1,
                b"extension info: usage: ctx extension info <extension> [--fetch] [--probe|--no-probe] [--json]",
             sink);
        };
        if let Err(rc) = self.records_readable(b"extension info", false, sink) {
            return rc;
        }
        let (name, pkg, remote) = if t.contains(&b'/') {
            if fetch {
                return refuse(
                    1,
                    b"extension info: a folder is read directly; --fetch fetches a catalog source into the cache",
                 sink);
            }
            if !is_dir(t) {
                return refuse(
                    1,
                    &q(&[b"extension info: no extension folder at ", t]),
                    sink,
                );
            }
            let Some(pkg) = enter(t) else {
                return refuse(2, &q(&[b"extension info: cannot resolve ", t]), sink);
            };
            let name = base(&pkg).to_vec();
            if !pkg_name_ok(&name) {
                return refuse(
                    1,
                    &q(&[
                        b"extension info: malformed extension name '",
                        &name,
                        b"' ",
                        PKG_RULE,
                    ]),
                    sink,
                );
            }
            (name, pkg, None)
        } else {
            let (name, catalog) = match source::parse(t) {
                Ok(Source::Catalog { name, catalog }) => (name, catalog),
                Ok(_) => {
                    return refuse(
                        1,
                        b"extension info: <extension> is a name, a name@<catalog>, or an extension folder path holding a slash",
                     sink)
                }
                Err(e) => return refuse(1, &q(&[b"extension info: ", &e]), sink),
            };
            if !pkg_name_ok(&name) {
                return refuse(
                    1,
                    &q(&[
                        b"extension info: malformed extension name '",
                        &name,
                        b"' ",
                        PKG_RULE,
                    ]),
                    sink,
                );
            }
            if catalog.is_empty() {
                if let Some(pkg) = self.catalog_dir(&name) {
                    if fetch {
                        return refuse(
                            1,
                            b"extension info: a local catalog folder is read directly; --fetch fetches a catalog source into the cache",
                         sink);
                    }
                    (name, pkg, None)
                } else {
                    match self.info_remote(&name, &catalog, fetch, sink) {
                        Ok(ev) => {
                            let root = ev.root.clone().unwrap_or_default();
                            let name = ev.name.clone();
                            (name, root, Some(ev))
                        }
                        Err(rc) => return rc,
                    }
                }
            } else {
                match self.info_remote(&name, &catalog, fetch, sink) {
                    Ok(ev) => {
                        let root = ev.root.clone().unwrap_or_default();
                        let name = ev.name.clone();
                        (name, root, Some(ev))
                    }
                    Err(rc) => return rc,
                }
            }
        };
        let rec = self.record(&name);
        if exists(&rec) && (!is_file(&rec) || !readable(&rec)) {
            return refuse(
                2,
                &q(&[
                    b"extension info: the install record of '",
                    &name,
                    b"' cannot be read",
                ]),
                sink,
            );
        }
        let local_m;
        let m = if let Some(m) = remote.as_ref().and_then(|e| e.manifest.as_ref()) {
            m
        } else {
            match manifest(&q(&[&pkg, b"/manifest"])) {
                Ok(m) => {
                    local_m = m;
                    &local_m
                }
                Err(e) => {
                    return refuse(
                        1,
                        &q(&[b"extension info: malformed extension manifest: ", &e]),
                        sink,
                    )
                }
            }
        };
        if run_probe && pkg.is_empty() && !m.probe.is_empty() {
            return refuse(
                1,
                b"extension info: --probe runs the declared probe from the extension tree; info --fetch reads only the manifest, so install the extension first and probe the installed copy",
             sink);
        }
        let (inst, iver) = if is_file(&rec) {
            (true, first_value(&rec_file(&rec), b"version"))
        } else {
            (false, Vec::new())
        };
        let decl = match self.decl_or(b"extension info", sink) {
            Ok(d) => d,
            Err(rc) => return rc,
        };
        let is_decl = Self::declared(&decl, &name).is_some();
        let mut hooks: Vec<&[u8]> = Vec::new();
        if !m.probe.is_empty() {
            hooks.push(b"probe");
        }
        if !pkg.is_empty() {
            for h in [&b"install"[..], b"uninstall"] {
                if is_file(&q(&[&pkg, b"/hooks/", h])) {
                    hooks.push(h);
                }
            }
        }
        let pr = self.probe(&name, &pkg, m, run_probe, sink);
        let answers = self.needs_answers(m);
        if json {
            let parts: Vec<Vec<u8>> = m
                .parts
                .iter()
                .map(|(t, p)| q(&[b"{\"type\":", &jq(t), b",\"path\":", &jq(p), b"}"]))
                .collect();
            let desc = if m.has_description {
                jq(m.description.strip_suffix(b"\n").unwrap_or(&m.description))
            } else {
                b"null".to_vec()
            };
            let lines = if pr.lines.is_empty() {
                b"[]".to_vec()
            } else {
                q(&[
                    b"[",
                    &pr.lines
                        .split(|&c| c == b'\n')
                        .map(jq)
                        .collect::<Vec<_>>()
                        .join(&b","[..]),
                    b"]",
                ])
            };
            let catalog_val: Vec<u8> = remote
                .as_ref()
                .map(|e| e.catalog.clone())
                .unwrap_or_else(|| b"local".to_vec());
            let source_val: Vec<u8> = remote
                .as_ref()
                .map(|e| e.resolved.clone())
                .unwrap_or_else(|| self.shown(&pkg));
            let commit_val = remote
                .as_ref()
                .map(|e| e.commit.clone())
                .unwrap_or_default();
            let sha_val = remote.as_ref().map(|e| e.sha.clone()).unwrap_or_default();
            out(
                &q(&[
                    b"{\"name\":",
                    &jq(&name),
                    b",\"catalog\":",
                    &jq(&catalog_val),
                    b",\"source\":",
                    &jq(&source_val),
                    b",\"commit\":",
                    &jopt(&commit_val),
                    b",\"sha256\":",
                    &jopt(&sha_val),
                    b",\"version\":",
                    &jq(&m.version),
                    b",\"kind\":",
                    &jq(&m.kind),
                    b",\"driver\":",
                    &jopt(&m.driver),
                    b",\"format\":",
                    if m.format.is_empty() {
                        &b"null"[..]
                    } else {
                        &m.format[..]
                    },
                    b",\"category\":",
                    &jopt(&m.category),
                    b",\"summary\":",
                    &jq(&m.summary),
                    b",\"pitch\":",
                    &jopt(&m.pitch),
                    b",\"when\":",
                    &jopt(&m.when),
                    b",\"os\":",
                    &jlist(m.os.iter().map(Vec::as_slice)),
                    b",\"needs\":",
                    &Self::needs_json(&answers),
                    b",\"tags\":",
                    &jlist(m.tags.split(|&c| c == b' ')),
                    b",\"parts\":[",
                    &parts.join(&b","[..]),
                    b"],\"description\":",
                    &desc,
                    b",\"installed\":",
                    jbool(inst),
                    b",\"installed_version\":",
                    &jopt(&iver),
                    b",\"declared\":",
                    jbool(is_decl),
                    b",\"lifecycle\":",
                    &jlist(hooks.into_iter()),
                    b",\"probe\":{\"status\":",
                    &jq(&pr.status),
                    b",\"code\":",
                    if pr.code.is_empty() {
                        &b"null"[..]
                    } else {
                        &pr.code[..]
                    },
                    b",\"lines\":",
                    &lines,
                    b"}}\n",
                ]),
                sink,
            );
            return 0;
        }
        let root_disp = self.shown(&pkg);
        let mut o = q(&[b"extension: ", &name, b"\n"]);
        if let Some(ev) = &remote {
            if !ev.workspace_local {
                o.extend_from_slice(&q(&[b"catalog: ", &ev.catalog, b"\n"]));
            }
            if ev.local {
                o.extend_from_slice(&q(&[b"root: ", &root_disp, b"\n"]));
            } else {
                if !ev.resolved.is_empty() {
                    o.extend_from_slice(&q(&[b"source: ", &ev.resolved, b"\n"]));
                }
                let pin = if !ev.commit.is_empty() {
                    ev.commit.clone()
                } else {
                    ev.sha.clone()
                };
                if !pin.is_empty() {
                    o.extend_from_slice(&q(&[b"cached: ", &pin, b"\n"]));
                }
            }
        } else {
            o.extend_from_slice(&q(&[b"root: ", &root_disp, b"\n"]));
        }
        o.extend_from_slice(&q(&[b"version: ", &m.version, b"\nkind: ", &m.kind, b"\n"]));
        let opt = |o: &mut Vec<u8>, k: &[u8], v: &[u8]| {
            if !v.is_empty() {
                o.extend_from_slice(&q(&[k, b": ", v, b"\n"]));
            }
        };
        opt(&mut o, b"driver", &m.driver);
        opt(&mut o, b"format", &m.format);
        opt(&mut o, b"category", &m.category);
        o.extend_from_slice(&q(&[b"summary: ", &m.summary, b"\n"]));
        opt(&mut o, b"pitch", &m.pitch);
        opt(&mut o, b"when", &m.when);
        if !m.os.is_empty() {
            o.extend_from_slice(&q(&[b"os: ", &m.os.join(&b" "[..]), b"\n"]));
        }
        Self::needs_text(&mut o, &answers);
        if !m.tags.is_empty() {
            let tags: Vec<&[u8]> = m
                .tags
                .split(|&c| crate::discovery::space(c))
                .filter(|t| !t.is_empty())
                .collect();
            o.extend_from_slice(&q(&[b"tags: ", &tags.join(&b", "[..]), b"\n"]));
        }
        let parts: Vec<Vec<u8>> = m.parts.iter().map(|(t, p)| q(&[t, b": ", p])).collect();
        o.extend_from_slice(&q(&[
            b"parts (under .contexture/extensions/): ",
            &parts.join(&b", "[..]),
            b"\n",
        ]));
        let st = if inst {
            let mut s = if iver.is_empty() {
                b"installed".to_vec()
            } else {
                q(&[b"installed ", &iver])
            };
            if is_decl {
                s.extend_from_slice(b", declared");
            }
            if !iver.is_empty() && iver != m.version {
                s.extend_from_slice(&q(&[b", catalog holds ", &m.version]));
            }
            s
        } else if is_decl {
            b"declared, not installed".to_vec()
        } else {
            b"not installed".to_vec()
        };
        o.extend_from_slice(&q(&[b"status: ", &st, b"\n"]));
        if pr.status == b"error" {
            o.extend_from_slice(&q(&[b"probe: error (rc ", &pr.code, b")\n"]));
        } else {
            o.extend_from_slice(&q(&[b"probe: ", &pr.status, b"\n"]));
        }
        if !pr.lines.is_empty() {
            for l in pr.lines.split(|&c| c == b'\n') {
                o.extend_from_slice(&q(&[b"  ", l, b"\n"]));
            }
        }
        if m.has_description {
            o.extend_from_slice(b"description:\n");
            for l in m
                .description
                .split(|&c| c == b'\n')
                .collect::<Vec<_>>()
                .split_last()
                .map(|(_, l)| l.to_vec())
                .unwrap_or_default()
            {
                o.extend_from_slice(&q(&[b"  ", l, b"\n"]));
            }
        }
        out(&o, sink);
        0
    }

    /// A bare name or name@<catalog> resolved for info from the configured catalogs and the
    /// official: the local folder is checked by the caller first. The catalogs read the cache, or
    /// fetch their list when the human's go names it; the selected entry's tree is fetched only
    /// when `fetch` names that act. A name in more than one configured catalog refuses naming
    /// both and the name@<catalog> form.
    fn info_remote(
        &self,
        name: &[u8],
        catalog: &[u8],
        fetch: bool,
        sink: &mut Output,
    ) -> Result<EntryView, i32> {
        // A named catalog builds and fetches only its own view; an unqualified name reads every
        // configured catalog, since uniqueness cannot be proven without reading them.
        let set = self.catalog_rows(b"extension info", sink)?;
        let names: Vec<&[u8]> = set.rows.iter().map(|r| r.name.as_slice()).collect();
        if !catalog.is_empty() && !names.contains(&catalog) {
            if catalog == b"official" {
                return Err(refuse(
                    1,
                    b"extension info: the official catalog is off (catalog.official: none); ctx extension catalog list names the configured catalogs",
                 sink));
            }
            return Err(refuse(
                1,
                &q(&[
                    b"extension info: no catalog named '",
                    catalog,
                    b"' is configured (the configured catalogs: ",
                    &names.join(&b", "[..]),
                    b")",
                ]),
                sink,
            ));
        }
        let views = if catalog.is_empty() {
            self.catalog_views(b"extension info", fetch, sink)?
        } else {
            let Some(row) = set.rows.iter().find(|r| r.name == catalog) else {
                return Err(refuse(
                    1,
                    b"extension info: the named catalog is not configured",
                    sink,
                ));
            };
            vec![
                self.local_view(),
                self.configured_view(row, fetch, b"extension info", sink)?,
            ]
        };
        let configured: Vec<&CatalogView> = views.iter().skip(1).collect();
        let mut found: Vec<(&CatalogView, &CatalogLine)> = Vec::new();
        let mut unread: Vec<Vec<u8>> = Vec::new();
        for view in &configured {
            if !catalog.is_empty() && view.name != catalog {
                continue;
            }
            if !view.note.is_empty() {
                unread.push(view.name.clone());
                continue;
            }
            if let Some(line) = view.entries.iter().find(|l| l.name == name) {
                found.push((view, line));
            }
        }
        if !catalog.is_empty() {
            if let Some(view) = configured.iter().find(|v| v.name == catalog) {
                if !view.note.is_empty() {
                    if fetch {
                        let rc = if view.failed { 2 } else { 1 };
                        return Err(refuse(
                            rc,
                            &q(&[
                                b"extension info: the catalog '",
                                catalog,
                                b"': ",
                                &view.note,
                            ]),
                            sink,
                        ));
                    }
                    if view.note.starts_with(b"not cached") {
                        return Err(refuse(
                            1,
                            &q(&[
                                b"extension info: the catalog '",
                                catalog,
                                b"' is not in the cache (",
                                &view.note,
                                b"); run ctx extension info ",
                                name,
                                b"@",
                                catalog,
                                b" --fetch (on the human's go) to fetch it",
                            ]),
                            sink,
                        ));
                    }
                    let rc = if view.failed { 2 } else { 1 };
                    return Err(refuse(
                        rc,
                        &q(&[
                            b"extension info: the catalog '",
                            catalog,
                            b"': ",
                            &view.note,
                        ]),
                        sink,
                    ));
                }
            }
        }
        if found.len() > 1 {
            let names: Vec<&[u8]> = found.iter().map(|(v, _)| v.name.as_slice()).collect();
            return Err(refuse(
                1,
                &q(&[
                    b"extension info: the extension '",
                    name,
                    b"' is in more than one catalog (",
                    &names.join(&b", "[..]),
                    b"); name it ",
                    name,
                    b"@<catalog>",
                ]),
                sink,
            ));
        }
        let Some((view, line)) = found.first().copied() else {
            if !catalog.is_empty() {
                return Err(refuse(
                    1,
                    &q(&[
                        b"extension info: the catalog '",
                        catalog,
                        b"' holds no extension '",
                        name,
                        b"'",
                    ]),
                    sink,
                ));
            }
            if !unread.is_empty() && !fetch {
                let names: Vec<&[u8]> = unread.iter().map(Vec::as_slice).collect();
                return Err(refuse(
                    1,
                    &q(&[
                        b"extension info: no cached catalog holds '",
                        name,
                        b"' (",
                        &names.join(&b", "[..]),
                        b" not cached); run ctx extension info ",
                        name,
                        b" --fetch (on the human's go) to fetch them",
                    ]),
                    sink,
                ));
            }
            let names: Vec<&[u8]> = configured.iter().map(|v| v.name.as_slice()).collect();
            return Err(refuse(
                1,
                &q(&[
                    b"extension info: no catalog holds '",
                    name,
                    b"' (the configured catalogs: ",
                    &names.join(&b", "[..]),
                    b")",
                ]),
                sink,
            ));
        };
        let ev = self.entry_view(view, line, fetch, b"extension info");
        if fetch && ev.local {
            return Err(refuse(
                1,
                b"extension info: a local catalog folder is read directly; --fetch fetches a catalog source into the cache",
             sink));
        }
        if ev.root.is_none() && ev.manifest.is_none() {
            let rc = if ev.failed { 2 } else { 1 };
            return Err(refuse(rc, &q(&[b"extension info: ", &ev.note]), sink));
        }
        Ok(ev)
    }

    /// An extension folder as info shows it: '.' for the workspace root, a drawer path as
    /// .contexture/<rest>, a workspace path relative to the root, any other path whole.
    fn shown(&self, pkg: &[u8]) -> Vec<u8> {
        let rp = self.d.root.strip_suffix(b"/").unwrap_or(&self.d.root);
        let dp = self.d.dir.strip_suffix(b"/").unwrap_or(&self.d.dir);
        if pkg == self.d.root.as_slice() {
            return b".".to_vec();
        }
        if let Some(r) = pkg.strip_prefix(dp).and_then(|r| r.strip_prefix(b"/")) {
            return if dp.is_empty() {
                pkg.strip_prefix(b"/").unwrap_or(pkg).to_vec()
            } else {
                q(&[b".contexture/", r])
            };
        }
        if let Some(r) = pkg.strip_prefix(rp).and_then(|r| r.strip_prefix(b"/")) {
            return r.to_vec();
        }
        pkg.to_vec()
    }

    /// The extension's configuration line from a source, its pin, its git ref, and the record's
    /// module lines: every module installed under another name rides as --as=<original>=<installed>;
    /// whether any did.
    fn declared_line(
        &self,
        name: &[u8],
        src: &[u8],
        pin: &[u8],
        reference: &[u8],
    ) -> (Vec<u8>, bool) {
        let mut line = src.to_vec();
        if !pin.is_empty() {
            line.extend_from_slice(&q(&[b" pin=", pin]));
        }
        if !reference.is_empty() {
            line.extend_from_slice(&q(&[b" ref=", reference]));
        }
        let mut renamed = false;
        for r in rec_file(&self.record(name)) {
            if r.f.len() == 3 && r.f[0] == b"module" && r.f[1] != r.f[2] {
                line.extend_from_slice(&q(&[b" --as=", &r.f[2], b"=", &r.f[1]]));
                renamed = true;
            }
            if r.f.len() == 3 && r.f[0] == b"container" && r.f[1] != r.f[2] {
                line.extend_from_slice(&q(&[b" --as=container:", &r.f[2], b"=", &r.f[1]]));
                renamed = true;
            }
        }
        (line, renamed)
    }

    /// The line source a folder shows: a path inside the workspace relative to its root, any other
    /// path whole.
    fn folder_source(&self, root: &[u8]) -> Vec<u8> {
        match root
            .strip_prefix(self.d.root.as_slice())
            .and_then(|r| r.strip_prefix(b"/"))
        {
            Some(r) => q(&[b"./", r]),
            None => root.to_vec(),
        }
    }

    /// The currently installed copy's declarations, read from the install record's module and
    /// container lines, each installed module's own manifest, and each live container
    /// declaration; None when no record holds.
    fn installed_decls(&self, name: &[u8], sink: &mut Output) -> Option<Decls> {
        let rec = self.record(name);
        if !is_file(&rec) {
            return None;
        }
        let mut d = Decls::default();
        let lines = rec_file(&rec);
        for r in &lines {
            if r.f.len() == 3 && r.f[0] == b"module" {
                let file = q(&[&self.d.dir, b"/extensions/modules/", &r.f[1], b"/module"]);
                if is_file(&file) {
                    decls::add_module(&mut d, &r.f[2], &file);
                }
            }
        }
        let store = ctx_record::store::Store::open(&self.d.root, crate::store_verbs::wire::NS);
        for r in &lines {
            if r.f.len() != 3 || r.f[0] != b"container" {
                continue;
            }
            // the record line reads 'container <installed> <original>': the row carries the
            // manifest's original name so the changed set compares like with like, while the
            // live declaration is read under the installed name
            let mut row = decls::ContainerRow {
                name: r.f[2].clone(),
                file: Vec::new(),
                ..Default::default()
            };
            match crate::store_verbs::declaration::live_lines(
                &store,
                &r.f[1],
                b"extension preview",
                sink,
            ) {
                Ok(Some(v)) => row.lines = v,
                Ok(None) => row.note = b"no live declaration".to_vec(),
                Err(_) => row.note = b"the declaration cannot be read".to_vec(),
            }
            d.containers.push(row);
        }
        Some(d)
    }

    /// The declaration preview in stdout before any write: the new tree's six sections, and,
    /// when an installed copy is known, the changed set.
    #[expect(
        clippy::too_many_arguments,
        reason = "the declaration preview carries the label, name, source, both declarations, size and the sink"
    )]
    fn preview(
        &self,
        label: &[u8],
        name: &[u8],
        source: &[u8],
        new: &Decls,
        old: Option<(&Decls, bool)>,
        size: &[u8],
        sink: &mut Output,
    ) {
        out(&decls::render(label, name, source, new, old, size), sink);
    }

    /// Resolve one install source in the parser's fixed order: a folder (read from the working
    /// folder, or the workspace root for a declaration), an http(s) archive fetched into the
    /// cache, a git URL or a GitHub source fetched through the machine's git, or a catalog name
    /// resolved through the local catalog folder and the configured catalogs. A configuration
    /// line carries a git URL's ref as its own ref= token, since an unquoted value cuts at a #.
    fn resolve(
        &self,
        arg: &[u8],
        pin: &[u8],
        reference: &[u8],
        label: &[u8],
        bare: bool,
        sink: &mut Output,
    ) -> Result<Target, i32> {
        let parsed = match source::parse(arg) {
            Ok(s) => s,
            Err(e) => return Err(refuse(1, &q(&[label, b": ", &e]), sink)),
        };
        if !reference.is_empty() && !matches!(parsed, Source::Git { .. }) {
            return Err(refuse(
                1,
                &q(&[
                    label,
                    b": a ref= token belongs to a git URL source; a GitHub source carries its ref after @",
                ]),
             sink));
        }
        match parsed {
            Source::Folder(p) => {
                if !pin.is_empty() {
                    return Err(refuse(
                        1,
                        &q(&[label, b": a folder source carries no pin"]),
                        sink,
                    ));
                }
                let path = if bare && !source::is_absolute(&p) {
                    q(&[&self.d.root, b"/", &p])
                } else {
                    p.clone()
                };
                if !is_dir(&path) {
                    return Err(if bare {
                        refuse(1, &q(&[label, b": no extension at ", arg]), sink)
                    } else {
                        refuse(1, &q(&[label, b": no extension folder at ", arg]), sink)
                    });
                }
                let Some(root) = enter(&path) else {
                    return Err(refuse(2, &q(&[label, b": cannot resolve ", arg]), sink));
                };
                let shown = if bare {
                    arg.to_vec()
                } else {
                    self.folder_source(&root)
                };
                Ok(Target {
                    root,
                    source: shown,
                    pin: Vec::new(),
                    reference: Vec::new(),
                    size: Vec::new(),
                })
            }
            Source::Archive { url, sha } => {
                let given = if sha.is_empty() { pin.to_vec() } else { sha };
                if !given.is_empty() && given.len() != 64 {
                    return Err(refuse(
                        1,
                        &q(&[label, b": an archive source's pin is its sha256 (64 hex)"]),
                        sink,
                    ));
                }
                let f = match cache::archive(&url, &given, &self.d.root) {
                    Ok(f) => f,
                    Err(f) => return Err(refuse(f.rc, &q(&[label, b": ", &f.stderr]), sink)),
                };
                let name = base(&f.root).to_vec();
                if !pkg_name_ok(&name) {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the archive's top folder '",
                            &name,
                            b"' breaks the extension name rule ",
                            PKG_RULE,
                        ]),
                        sink,
                    ));
                }
                Ok(Target {
                    root: f.root,
                    source: url,
                    pin: f.pin,
                    reference: Vec::new(),
                    size: f.length.map(archive_size).unwrap_or_default(),
                })
            }
            Source::Catalog { name, catalog } => {
                if !pin.is_empty() {
                    return Err(refuse(
                        1,
                        &q(&[label, b": a catalog source carries no pin"]),
                        sink,
                    ));
                }
                if !pkg_name_ok(&name) {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": malformed extension name '",
                            &name,
                            b"' ",
                            PKG_RULE,
                        ]),
                        sink,
                    ));
                }
                self.resolve_catalog(&name, &catalog, label, sink)
            }
            Source::Git {
                url,
                reference: from_arg,
            } => {
                let r = if reference.is_empty() {
                    from_arg
                } else {
                    reference.to_vec()
                };
                let f = match git::fetch(&url, b"", &r, pin, &self.d.root) {
                    Ok(f) => f,
                    Err(f) => return Err(refuse(f.rc, &q(&[label, b": ", &f.stderr]), sink)),
                };
                let root = repo_root(f.root, label, arg, None, &r, sink)?;
                let name = base(&root).to_vec();
                if !pkg_name_ok(&name) {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the git source's folder '",
                            &name,
                            b"' breaks the extension name rule ",
                            PKG_RULE,
                        ]),
                        sink,
                    ));
                }
                Ok(Target {
                    root,
                    source: url,
                    pin: f.commit,
                    reference: r,
                    size: Vec::new(),
                })
            }
            Source::GitHub {
                path,
                reference: from_arg,
            } => {
                if !reference.is_empty() {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": a GitHub source carries its ref after @, not as a ref= token",
                        ]),
                        sink,
                    ));
                }
                let Some((url, sub)) = git::github(&path) else {
                    return Err(refuse(
                        1,
                        b"a GitHub source is owner/repo[/subfolder]@<ref>",
                        sink,
                    ));
                };
                if sub.is_empty() {
                    // a repository with no subfolder is read whole: the extension is its root,
                    // or its one child, which the repository's own shape names
                    let f = match git::fetch(&url, b"", &from_arg, pin, &self.d.root) {
                        Ok(f) => f,
                        Err(f) => return Err(refuse(f.rc, &q(&[label, b": ", &f.stderr]), sink)),
                    };
                    let root = repo_root(f.root, label, arg, Some(&path), &from_arg, sink)?;
                    let name = base(&root).to_vec();
                    if !pkg_name_ok(&name) {
                        return Err(refuse(
                            1,
                            &q(&[
                                label,
                                b": the GitHub source's folder '",
                                &name,
                                b"' breaks the extension name rule ",
                                PKG_RULE,
                            ]),
                            sink,
                        ));
                    }
                    return Ok(Target {
                        root,
                        source: arg.to_vec(),
                        pin: f.commit,
                        reference: Vec::new(),
                        size: Vec::new(),
                    });
                }
                let name = base(&sub).to_vec();
                if !pkg_name_ok(&name) {
                    return Err(refuse(
                        1,
                        &q(&[
                            label,
                            b": the GitHub source's folder '",
                            &name,
                            b"' breaks the extension name rule ",
                            PKG_RULE,
                        ]),
                        sink,
                    ));
                }
                let f = match git::pick(&url, &sub, &from_arg, pin, arg, &name, &self.d.root) {
                    Ok(f) => f,
                    Err(f) => return Err(refuse(f.rc, &q(&[label, b": ", &f.stderr]), sink)),
                };
                Ok(Target {
                    root: f.root,
                    source: arg.to_vec(),
                    pin: f.commit,
                    reference: Vec::new(),
                    size: fetch_size(f.files, f.bytes),
                })
            }
        }
    }

    /// ctx extension install|uninstall with their flags: the extension resolved and refused before
    /// the run, the run, then the extension line written or removed.
    fn run_verb(&self, verb: &[u8], args: &[Vec<u8>], sink: &mut Output) -> i32 {
        let label = q(&[b"extension ", verb]);
        let say = |rc: i32, t: &[u8], sink: &mut Output| refuse(rc, &q(&[&label, b": ", t]), sink);
        type Flags<'a> = (
            Vec<u8>,
            Vec<u8>,
            Vec<u8>,
            Vec<(Vec<u8>, Vec<u8>)>,
            Vec<&'a [u8]>,
        );
        let (mut old, mut data, mut dcfg, mut aliases, mut pos): Flags<'_> = Default::default();
        let mut caliases: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for a in args {
            match flags::classify(a) {
                flags::Kind::Flag {
                    name: b"backup-old",
                    value: None,
                } => match old_answer_flag(&old, a, b"backup") {
                    Ok(v) => old = v,
                    Err(line) => return say(1, &line, sink),
                },
                flags::Kind::Flag {
                    name: b"delete-old",
                    value: None,
                } => match old_answer_flag(&old, a, b"delete") {
                    Ok(v) => old = v,
                    Err(line) => return say(1, &line, sink),
                },
                flags::Kind::Flag {
                    name: b"driver-config",
                    value: Some(pair),
                } => {
                    if let Some((rc, line)) = driver_config_verb_refusal(verb) {
                        return say(rc, line, sink);
                    }
                    let shaped = pair.first().is_some_and(u8::is_ascii_alphabetic)
                        && pair
                            .iter()
                            .enumerate()
                            .any(|(i, &c)| c == b'=' && i >= 1 && i + 1 < pair.len());
                    let key = &pair[..pair.iter().position(|&c| c == b'=').unwrap_or(pair.len())];
                    if !shaped
                        || !key
                            .iter()
                            .all(|&c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
                    {
                        return refuse(
                            1,
                            &q(&[
                                b"extension install: malformed ",
                                a,
                                b" (--driver-config=<key>=<value>)",
                            ]),
                            sink,
                        );
                    }
                    if pair.contains(&b'\n') {
                        return refuse(
                            1,
                            &q(&[
                                b"extension install: malformed ",
                                a,
                                b" (a value holds no line break)",
                            ]),
                            sink,
                        );
                    }
                    dcfg.extend_from_slice(&q(&[pair, b"\n"]));
                }
                flags::Kind::Flag {
                    name: b"keep-data",
                    value: None,
                } => {
                    if data == b"keep" {
                        return refuse(1, &q(&[&label, b": ", a, b" is given twice"]), sink);
                    }
                    if !data.is_empty() {
                        return refuse(1, &q(&[&label, b": --keep-data and --delete-data together; give the one answer the human chose"]), sink);
                    }
                    data = b"keep".to_vec();
                }
                flags::Kind::Flag {
                    name: b"delete-data",
                    value: None,
                } => {
                    if data == b"delete" {
                        return refuse(1, &q(&[&label, b": ", a, b" is given twice"]), sink);
                    }
                    if !data.is_empty() {
                        return refuse(1, &q(&[&label, b": --keep-data and --delete-data together; give the one answer the human chose"]), sink);
                    }
                    data = b"delete".to_vec();
                }
                flags::Kind::Flag {
                    name: b"as",
                    value: Some(pair),
                } => {
                    if verb != b"install" {
                        return say(1, b"--as names an install alias; an uninstall takes the installed extension alone", sink);
                    }
                    if let Err(e) = as_ok(a) {
                        return refuse(1, &q(&[b"extension install: ", &e]), sink);
                    }
                    let eq = pair.iter().position(|&c| c == b'=').unwrap_or(pair.len());
                    if let Some(rest) = pair.strip_prefix(b"container:") {
                        let e = rest.iter().position(|&c| c == b'=').unwrap_or(rest.len());
                        let (cn, ca) = (rest[..e].to_vec(), rest[e + 1..].to_vec());
                        if caliases.iter().any(|(x, _)| *x == cn) {
                            return refuse(
                                1,
                                &q(&[
                                    b"extension install: --as names the container '",
                                    &cn,
                                    b"' twice",
                                ]),
                                sink,
                            );
                        }
                        if caliases.iter().any(|(_, y)| *y == ca) {
                            return refuse(
                                1,
                                &q(&[
                                    b"extension install: --as names the alias '",
                                    &ca,
                                    b"' twice",
                                ]),
                                sink,
                            );
                        }
                        caliases.push((cn, ca));
                        continue;
                    }
                    let (m, al) = (pair[..eq].to_vec(), pair[eq + 1..].to_vec());
                    if aliases.iter().any(|(x, _)| *x == m) {
                        return refuse(
                            1,
                            &q(&[
                                b"extension install: --as names the module '",
                                &m,
                                b"' twice",
                            ]),
                            sink,
                        );
                    }
                    if aliases.iter().any(|(_, y)| *y == al) {
                        return refuse(
                            1,
                            &q(&[
                                b"extension install: --as names the alias '",
                                &al,
                                b"' twice",
                            ]),
                            sink,
                        );
                    }
                    aliases.push((m, al));
                }
                _ => pos.push(a),
            }
        }
        let ans = Answers {
            old: old.clone(),
            dcfg,
            pin: Vec::new(),
        };
        if verb == b"install" && pos.is_empty() && aliases.is_empty() {
            if let Some(line) = bare_driver_config_refusal(&ans.dcfg) {
                return refuse(1, line, sink);
            }
            return self.bare(&ans, sink);
        }
        let [arg] = pos.as_slice() else {
            return say(
                1,
                &q(&[b"usage: ctx extension ", verb, b" <extension>"]),
                sink,
            );
        };
        let (target, source, pin, reference, size) = if verb == b"install" {
            let t = match self.resolve(arg, b"", b"", b"extension install", false, sink) {
                Ok(t) => t,
                Err(rc) => return rc,
            };
            (t.root, t.source, t.pin, t.reference, t.size)
        } else {
            let target = if arg.contains(&b'/') {
                if !is_dir(arg) {
                    return say(1, &q(&[b"no extension folder at ", arg]), sink);
                }
                match enter(arg) {
                    Some(t) => t,
                    None => return say(2, &q(&[b"cannot resolve ", arg]), sink),
                }
            } else if !pkg_name_ok(arg) {
                return say(
                    1,
                    &q(&[b"malformed extension name '", arg, b"' ", PKG_RULE]),
                    sink,
                );
            } else {
                match self.catalog_dir(arg) {
                    Some(t) => t,
                    None => arg.to_vec(),
                }
            };
            (target, Vec::new(), Vec::new(), Vec::new(), Vec::new())
        };
        for (m, _) in &aliases {
            if !is_dir(&q(&[&target, b"/.contexture/extensions/modules/", m])) {
                return refuse(
                    1,
                    &q(&[
                        b"extension install: --as names no module of the extension: '",
                        m,
                        b"'",
                    ]),
                    sink,
                );
            }
        }
        if !caliases.is_empty() {
            if let Ok(m) = manifest(&q(&[&target, b"/manifest"])) {
                for (cn, _) in &caliases {
                    if !m.containers.iter().any(|c| c.name == *cn) {
                        return refuse(
                            1,
                            &q(&[
                                b"extension install: --as=container: names no container of the extension: '",
                                cn,
                                b"'",
                            ]),
                         sink);
                    }
                }
            }
        }
        if !is_dir(&self.d.root) {
            return say(
                2,
                &q(&[b"cannot enter workspace root: ", &self.d.root]),
                sink,
            );
        }
        let name = base(&target).to_vec();
        let was = is_file(&self.record(&name));
        if verb == b"install" {
            let new = decls::read(&target);
            let old = self.installed_decls(&name, sink);
            self.preview(
                b"extension install",
                &name,
                &source,
                &new,
                old.as_ref().map(|d| (d, false)),
                &size,
                sink,
            );
        }
        let mut pairs: Vec<Vec<u8>> = aliases.iter().map(|(m, a)| q(&[m, b"=", a])).collect();
        for (n, a) in &caliases {
            pairs.push(q(&[b"container:", n, b"=", a]));
        }
        let answer = data.as_slice();
        let run = Answers {
            old: ans.old.clone(),
            dcfg: ans.dcfg.clone(),
            pin: pin.clone(),
        };
        let rc = self.exec(verb, &target, &pairs.join(&b' '), answer, &run, sink);
        if rc != 0 {
            return rc;
        }
        let key = q(&[b"extension.", &name]);
        if verb == b"uninstall" {
            if !was {
                return 0;
            }
            if crate::config::writer::write(
                &self.d.dir,
                &key,
                crate::config::writer::Mode::Unset,
                ctx_storage::LOCK_WAIT,
                sink,
            ) != 0
            {
                return refuse(
                    2,
                    &q(&[
                        b"extension uninstall: removed, but the workspace configuration's extension.",
                        &name,
                        b" line could not be removed",
                    ]),
                 sink);
            }
            return 0;
        }
        let (line, _) = self.declared_line(&name, &source, &pin, &reference);
        if crate::config::writer::write(
            &self.d.dir,
            &key,
            crate::config::writer::Mode::Raw(&line),
            ctx_storage::LOCK_WAIT,
            sink,
        ) != 0
        {
            return refuse(
                2,
                &q(&[
                    b"extension install: installed, but the workspace configuration's extension.",
                    &name,
                    b" line could not be written",
                ]),
                sink,
            );
        }
        0
    }

    /// package_exec: the installer or uninstaller run in process from the workspace root, handed
    /// that root, with its answers in the environment it reads; a signal the engine receives is
    /// the run's.
    fn exec(
        &self,
        verb: &[u8],
        target: &[u8],
        aliases: &[u8],
        data: &[u8],
        ans: &Answers,
        sink: &mut Output,
    ) -> i32 {
        if !crate::root::enter_root(&self.d.root) {
            sink.err(&q(&[
                b"ctx: cannot enter workspace root: ",
                &self.d.root,
                b"\n",
            ]));
            return 2;
        }
        std::env::set_var("CTX_ROOT", path_of(&self.d.root));
        std::env::set_var("CTX_PACKAGE_AS", path_of(aliases));
        std::env::set_var("CTX_PACKAGE_DATA", path_of(data));
        std::env::set_var("CTX_PACKAGE_OLD", path_of(&ans.old));
        std::env::set_var("CTX_PACKAGE_DRIVER_CONFIG", path_of(&ans.dcfg));
        std::env::set_var("CTX_PACKAGE_PIN", path_of(&ans.pin));
        let arg = [path_of(target).into_os_string()];
        if verb == b"install" {
            super::install::main(&self.d.root, &arg, sink)
        } else {
            super::uninstall::main(&self.d.root, &arg, sink)
        }
    }

    /// package_declared_install: every declared extension the install record lacks, each with its
    /// declared flags, after every pending line passed its checks; a driver extension left out
    /// with one line each.
    fn bare(&self, ans: &Answers, sink: &mut Output) -> i32 {
        let rows = match self.decl_or(b"extension install", sink) {
            Ok(rows) => rows,
            Err(rc) => return rc,
        };
        if rows.is_empty() {
            out(b"extension install: no extension is declared (the workspace configuration holds no extension.<name> line)\n", sink);
            return 0;
        }
        type PlanRow = (
            Vec<u8>,
            Vec<u8>,
            Vec<u8>,
            Vec<u8>,
            Vec<u8>,
            Vec<u8>,
            Vec<u8>,
            Decls,
            Vec<u8>,
        );
        let mut plan: Vec<PlanRow> = Vec::new();
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let mut skipped = false;
        for row in &rows {
            let name = row.first().cloned().unwrap_or_default();
            let lead = q(&[b"extension install: extension.", &name]);
            if !pkg_name_ok(&name) {
                return refuse(
                    1,
                    &q(&[
                        b"extension install: malformed declared extension name 'extension.",
                        &name,
                        b"' ",
                        PKG_RULE,
                    ]),
                    sink,
                );
            }
            if seen.contains(&name) {
                return refuse(
                    1,
                    &q(&[
                        b"extension install: extension '",
                        &name,
                        b"' is declared twice in the workspace configuration",
                    ]),
                    sink,
                );
            }
            seen.push(name.clone());
            if let Err(Stop::Exit(rc)) = super::settle::settle(
                &self.d.root,
                &self.state,
                &name,
                b"extension install",
                b"install",
                sink,
            ) {
                return rc;
            }
            if is_file(&self.record(&name)) {
                continue;
            }
            let src = row.get(1).cloned().unwrap_or_default();
            if src.is_empty() {
                return refuse(1, &q(&[&lead, b" declares no source"]), sink);
            }
            let mut pin = Vec::new();
            let mut reference = Vec::new();
            let mut alias_tokens: Vec<&[u8]> = Vec::new();
            for f in &row[2.min(row.len())..] {
                if let Some(v) = f.strip_prefix(b"pin=") {
                    if !pin.is_empty() {
                        return refuse(1, &q(&[&lead, b": the pin is given twice"]), sink);
                    }
                    if !matches!(v.len(), 40 | 64) || !v.iter().all(u8::is_ascii_hexdigit) {
                        return refuse(
                            1,
                            &q(&[
                                &lead,
                                b": malformed pin '",
                                f,
                                b"' (pin=<a 40 or 64 hex commit, or a 64 hex sha256>)",
                            ]),
                            sink,
                        );
                    }
                    pin = v.iter().map(|c| c.to_ascii_lowercase()).collect();
                } else if let Some(v) = f.strip_prefix(b"ref=") {
                    if !reference.is_empty() {
                        return refuse(1, &q(&[&lead, b": the ref is given twice"]), sink);
                    }
                    if v.is_empty() {
                        return refuse(
                            1,
                            &q(&[&lead, b": malformed ref '", f, b"' (ref=<git ref>)"]),
                            sink,
                        );
                    }
                    reference = v.to_vec();
                } else {
                    alias_tokens.push(f);
                }
            }
            let t = match self.resolve(&src, &pin, &reference, &lead, true, sink) {
                Ok(t) => t,
                Err(rc) => return rc,
            };
            let root = t.root;
            if base(&root) != name.as_slice() {
                return refuse(
                    1,
                    &q(&[
                        &lead,
                        b" names the extension '",
                        base(&root),
                        b"' at ",
                        &src,
                    ]),
                    sink,
                );
            }
            let mut pairs: Vec<Vec<u8>> = Vec::new();
            for f in alias_tokens {
                if let Err(e) = as_ok(f) {
                    return refuse(1, &q(&[&lead, b": ", &e]), sink);
                }
                pairs.push(f[5..].to_vec());
            }
            let m = match manifest(&q(&[&root, b"/manifest"])) {
                Ok(m) => m,
                Err(e) => {
                    return refuse(
                        1,
                        &q(&[&lead, b": malformed extension manifest: ", &e]),
                        sink,
                    )
                }
            };
            if m.kind == b"driver" {
                out(
                    &q(&[
                        b"extension install: skipped the driver extension '",
                        &name,
                        b"': a driver extension installs only by name (ctx extension install ",
                        &name,
                        b"), since its install moves the record\n",
                    ]),
                    sink,
                );
                skipped = true;
                continue;
            }
            let shown = t.source;
            let d = decls::read(&root);
            plan.push((
                name,
                root,
                pairs.join(&b' '),
                shown,
                pin,
                t.pin,
                t.reference,
                d,
                t.size,
            ));
        }
        if plan.is_empty() {
            out(
                if skipped {
                    b"extension install: nothing to install: every other declared extension is installed\n"
                } else {
                    b"extension install: nothing to install: every declared extension is installed\n"
                },
                sink,
            );
            return 0;
        }
        for (name, root, pairs, source, declared_pin, pin, reference, new, size) in plan {
            self.preview(
                b"extension install",
                &name,
                &source,
                &new,
                None,
                &size,
                sink,
            );
            let run = Answers {
                old: ans.old.clone(),
                dcfg: ans.dcfg.clone(),
                pin: pin.clone(),
            };
            let rc = self.exec(b"install", &root, &pairs, b"", &run, sink);
            if rc != 0 {
                return refuse(
                    rc,
                    &q(&[
                        b"extension install: the declared extension '",
                        &name,
                        b"' did not install (rc ",
                        rc.to_string().as_bytes(),
                        b"); the extensions before it stay installed",
                    ]),
                    sink,
                );
            }
            let (line, renamed) = self.declared_line(&name, &source, &pin, &reference);
            if (renamed || (declared_pin.is_empty() && !pin.is_empty()))
                && crate::config::writer::write(
                    &self.d.dir,
                    &q(&[b"extension.", &name]),
                    crate::config::writer::Mode::Raw(&line),
                    ctx_storage::LOCK_WAIT,
                    sink,
                ) != 0
            {
                return refuse(
                    2,
                    &q(&[
                        b"extension install: installed, but the workspace configuration's extension.",
                        &name,
                        b" line could not be written",
                    ]),
                 sink);
            }
        }
        0
    }
}

/// An install record's modules as list shows them: each module line's installed name (an
/// alias read as '<alias> (alias of <module>)'), else the module folders its file lines hold.
fn modules_of(lines: &[Rec]) -> Vec<u8> {
    let mods: Vec<Vec<u8>> = lines
        .iter()
        .filter(|r| r.f.len() == 3 && r.f[0] == b"module")
        .map(|r| {
            if r.f[1] == r.f[2] {
                r.f[1].clone()
            } else {
                q(&[&r.f[1], b" (alias of ", &r.f[2], b")"])
            }
        })
        .collect();
    if !mods.is_empty() {
        return mods.join(&b", "[..]);
    }
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for r in lines
        .iter()
        .filter(|r| r.f.first().is_some_and(|w| w == b"file"))
    {
        let a: Vec<&[u8]> =
            r.f.get(3)
                .map(|p| p.split(|&c| c == b'/').collect())
                .unwrap_or_default();
        if a.len() >= 5
            && a[0] == b".contexture"
            && a[1] == b"extensions"
            && a[2] == b"modules"
            && !seen.iter().any(|s| s == a[3])
        {
            seen.push(a[3].to_vec());
        }
    }
    seen.join(&b", "[..])
}

/// An install record's containers as list shows them: each container line's installed name (an
/// alias read as '<alias> (alias of <name>)').
fn containers_of(lines: &[Rec]) -> Vec<u8> {
    lines
        .iter()
        .filter(|r| r.f.len() == 3 && r.f[0] == b"container")
        .map(|r| {
            if r.f[1] == r.f[2] {
                r.f[1].clone()
            } else {
                q(&[&r.f[1], b" (alias of ", &r.f[2], b")"])
            }
        })
        .collect::<Vec<_>>()
        .join(&b", "[..])
}

#[cfg(test)]
mod tests {
    use super::{
        as_ok, bare_driver_config_refusal, driver_config_verb_refusal, jq, old_answer_flag,
    };

    #[test]
    fn the_old_copy_answer_flags_accept_one_answer_and_refuse_two_together() {
        assert_eq!(
            old_answer_flag(b"", b"--backup-old", b"backup"),
            Ok(b"backup".to_vec())
        );
        assert_eq!(
            old_answer_flag(b"", b"--delete-old", b"delete"),
            Ok(b"delete".to_vec())
        );
        assert_eq!(
            old_answer_flag(b"backup", b"--backup-old", b"backup"),
            Err(b"--backup-old is given twice".to_vec())
        );
        assert_eq!(
            old_answer_flag(b"backup", b"--delete-old", b"delete"),
            Err(
                b"--backup-old and --delete-old together; give the one answer the human chose"
                    .to_vec()
            )
        );
        assert_eq!(
            old_answer_flag(b"delete", b"--backup-old", b"backup"),
            Err(
                b"--backup-old and --delete-old together; give the one answer the human chose"
                    .to_vec()
            )
        );
    }

    #[test]
    fn a_bare_driver_config_refuses_naming_the_extension_to_name() {
        assert_eq!(
            bare_driver_config_refusal(b"limit=2\n"),
            Some(&b"extension install: --driver-config sets one driver extension's setting; name that extension"[..])
        );
        assert_eq!(bare_driver_config_refusal(b""), None);
    }

    #[test]
    fn a_driver_config_on_an_uninstall_refuses_naming_its_install() {
        assert_eq!(
            driver_config_verb_refusal(b"uninstall"),
            Some((
                1,
                &b"--driver-config sets a driver extension's setting at its install; an uninstall takes none"[..]
            ))
        );
        assert_eq!(driver_config_verb_refusal(b"install"), None);
    }

    #[test]
    fn as_flags_and_json_strings_read_as_the_shell_did() {
        assert!(as_ok(b"--as=memos=journal").is_ok());
        assert_eq!(
            as_ok(b"--as=memos").err().unwrap_or_default(),
            b"malformed --as '--as=memos' (--as=<module>=<alias>)"
        );
        assert_eq!(
            as_ok(b"--as==x").err().unwrap_or_default(),
            b"malformed --as '--as==x' (--as=<module>=<alias>)"
        );
        assert!(as_ok(b"--as=a==b")
            .err()
            .unwrap_or_default()
            .starts_with(b"malformed --as '--as=a==b': a module name"));
        assert_eq!(
            jq(b"a\"b\\c\nd\te\x01\x7f\xc3\xa9"),
            b"\"a\\\"b\\\\c\\nd\\te\\u0001\\u007f\xc3\xa9\""
        );
    }
}
