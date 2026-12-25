//! Declarations as records: every container of a module is one declaration record in the
//! reserved `_decl` area of its module namespace, identified by module, parent, and name, names
//! unique per parent. The record's declared fields are `module`, `parent`, `name`, `description`,
//! `minting`, `fields`, `moves`, and `remove`, in that order, then its mechanical fields. The
//! grammar lives in `store_text`; this module owns the declaration record's shape, its keys, its
//! validation, its canonical emitted bytes, its store alias, and its trace key. Pure: no file,
//! clock, environment, or process.

use crate::contract::ERR_ENTITY_EXISTS;
use crate::record_write::mechanical::MECHANICAL;
use crate::store_rule::key::{namespace_ok, seg_ok};
use crate::store_text::{
    decl_check, moves_check, parse as parse_record, Decl, Field, Record, Shape, StoreTextError,
    StoreTextKind, ERR_SCHEMA_VIOLATION,
};

/// Storage's reserved declaration area at the top of every module namespace.
pub const DECL_AREA: &[u8] = b"_decl";
/// Storage's reserved trace area at the top of every module namespace.
pub const TRACE_AREA: &[u8] = b"_trace";
/// The store module's old declaration address prefix, kept as a read alias.
pub const STORE_CONTAINERS: &[u8] = b"containers";

/// One declaration record of a module: the declared fields in their stored order plus the
/// mechanical fields every record carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclarationRecord {
    pub module: Vec<u8>,
    pub parent: Vec<u8>,
    pub name: Vec<u8>,
    pub description: Vec<u8>,
    pub minting: Vec<u8>,
    pub fields: Vec<Vec<u8>>,
    pub moves: Vec<Vec<u8>>,
    pub remove: Option<Vec<u8>>,
    /// The four mechanical fields as stored; a parsed declaration carries all four.
    pub mechanical: Vec<Field>,
}

fn missing(field: &[u8]) -> StoreTextError {
    StoreTextError::new(
        ERR_SCHEMA_VIOLATION,
        StoreTextKind::DeclarationMissing {
            field: field.to_vec(),
        },
    )
}

fn one_line(rec: &Record, name: &[u8]) -> Result<Vec<u8>, StoreTextError> {
    let Some(f) = rec.field(name) else {
        return Err(missing(name));
    };
    if f.shape != Shape::Line || f.values.len() != 1 {
        return Err(StoreTextError::new(
            ERR_SCHEMA_VIOLATION,
            StoreTextKind::DeclarationShape {
                field: name.to_vec(),
            },
        ));
    }
    Ok(f.values[0].clone())
}

fn list_lines(rec: &Record, name: &[u8]) -> Vec<Vec<u8>> {
    rec.field(name)
        .filter(|f| f.shape == Shape::Line)
        .map(|f| f.values.clone())
        .unwrap_or_default()
}

impl DeclarationRecord {
    /// A declaration record holding its declared fields and no mechanical fields yet; the shared
    /// write path fills them at birth before [`DeclarationRecord::emit`].
    pub fn new(
        module: &[u8],
        parent: &[u8],
        name: &[u8],
        description: &[u8],
        minting: &[u8],
    ) -> DeclarationRecord {
        DeclarationRecord {
            module: module.to_vec(),
            parent: parent.to_vec(),
            name: name.to_vec(),
            description: description.to_vec(),
            minting: minting.to_vec(),
            fields: Vec::new(),
            moves: Vec::new(),
            remove: None,
            mechanical: Vec::new(),
        }
    }

    pub fn with_fields(mut self, fields: Vec<Vec<u8>>) -> DeclarationRecord {
        self.fields = fields;
        self
    }

    pub fn with_moves(mut self, moves: Vec<Vec<u8>>) -> DeclarationRecord {
        self.moves = moves;
        self
    }

    pub fn with_remove_never(mut self) -> DeclarationRecord {
        self.remove = Some(b"never".to_vec());
        self
    }

    pub fn with_mechanical(mut self, mechanical: Vec<Field>) -> DeclarationRecord {
        self.mechanical = mechanical;
        self
    }

    /// Parse and validate a declaration record's stored bytes.
    ///
    /// # Errors
    ///
    /// Returns `ERR_INVALID_ARGUMENT` for malformed record bytes or grammar lines, and
    /// `ERR_SCHEMA_VIOLATION` for a missing or malformed declaration field.
    pub fn parse(bytes: &[u8]) -> Result<DeclarationRecord, StoreTextError> {
        let rec = parse_record(bytes)?;
        let module = one_line(&rec, b"module")?;
        if !namespace_ok(&module) {
            return Err(StoreTextError::new(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::DeclarationModuleShape { module },
            ));
        }
        let parent = one_line(&rec, b"parent")?;
        let name = one_line(&rec, b"name")?;
        check_path(&parent, &name)?;
        let description = one_line(&rec, b"description")?;
        let minting = one_line(&rec, b"minting")?;
        if minting != b"given" && minting != b"generated" {
            return Err(StoreTextError::new(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::DeclarationMinting { value: minting },
            ));
        }
        let fields = list_lines(&rec, b"fields");
        let field_refs: Vec<&[u8]> = fields.iter().map(|l| l.as_slice()).collect();
        decl_check(&field_refs)?;
        let moves = list_lines(&rec, b"moves");
        let move_refs: Vec<&[u8]> = moves.iter().map(|l| l.as_slice()).collect();
        moves_check(&move_refs)?;
        let remove = match rec.field(b"remove") {
            None => None,
            Some(f) if f.shape == Shape::Line && f.values.len() == 1 => {
                let value = &f.values[0];
                if value != b"never" {
                    return Err(StoreTextError::new(
                        ERR_SCHEMA_VIOLATION,
                        StoreTextKind::DeclarationRemove {
                            value: value.clone(),
                        },
                    ));
                }
                Some(value.clone())
            }
            Some(_) => {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationShape {
                        field: b"remove".to_vec(),
                    },
                ));
            }
        };
        let mut mechanical = Vec::new();
        for name in MECHANICAL {
            let Some(f) = rec.field(name) else {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationMechanicalMissing {
                        field: name.to_vec(),
                    },
                ));
            };
            if f.shape != Shape::Line || f.values.len() != 1 {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationShape {
                        field: name.to_vec(),
                    },
                ));
            }
            let value = &f.values[0];
            match name {
                b"_change" => {
                    if !matches!(value.as_slice(), b"changed" | b"wrong" | b"not_said") {
                        return Err(StoreTextError::new(
                            ERR_SCHEMA_VIOLATION,
                            StoreTextKind::DeclarationMechanicalValue {
                                field: name.to_vec(),
                                value: value.clone(),
                            },
                        ));
                    }
                }
                b"_version" => {
                    let ok = std::str::from_utf8(value)
                        .ok()
                        .and_then(|s| s.parse::<u64>().ok())
                        .is_some_and(|n| n >= 1);
                    if !ok {
                        return Err(StoreTextError::new(
                            ERR_SCHEMA_VIOLATION,
                            StoreTextKind::DeclarationMechanicalValue {
                                field: name.to_vec(),
                                value: value.clone(),
                            },
                        ));
                    }
                }
                _ => {
                    if value.is_empty() {
                        return Err(StoreTextError::new(
                            ERR_SCHEMA_VIOLATION,
                            StoreTextKind::DeclarationMechanicalValue {
                                field: name.to_vec(),
                                value: value.clone(),
                            },
                        ));
                    }
                }
            }
            mechanical.push(f.clone());
        }
        let declared: [&[u8]; 8] = [
            b"module",
            b"parent",
            b"name",
            b"description",
            b"minting",
            b"fields",
            b"moves",
            b"remove",
        ];
        for f in &rec.fields {
            if !declared.contains(&f.name.as_slice()) && !MECHANICAL.contains(&f.name.as_slice()) {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationUnknown {
                        field: f.name.clone(),
                    },
                ));
            }
        }
        Ok(DeclarationRecord {
            module,
            parent,
            name,
            description,
            minting,
            fields,
            moves,
            remove,
            mechanical,
        })
    }

    /// The declaration grammar read as the typed declaration the write rules check, naming the
    /// container so a rule refusal can print its name.
    ///
    /// # Errors
    ///
    /// Returns the first malformed field or move line as the shared grammar's carrier.
    pub fn decl(&self) -> Result<Decl, StoreTextError> {
        let field_refs: Vec<&[u8]> = self.fields.iter().map(|l| l.as_slice()).collect();
        let move_refs: Vec<&[u8]> = self.moves.iter().map(|l| l.as_slice()).collect();
        Ok(
            Decl::parse_declaration(&field_refs, &move_refs, self.remove.as_deref())?
                .with_container(&self.name),
        )
    }

    /// The declaration's canonical stored bytes: declared fields in order `module`, `parent`,
    /// `name`, `description`, `minting`, `fields`, `moves`, `remove`, then the mechanical fields
    /// in their fixed order.
    pub fn emit(&self) -> Vec<u8> {
        let mut out = Record::default();
        out.fields
            .push(Field::line(b"module", vec![self.module.clone()]));
        out.fields
            .push(Field::line(b"parent", vec![self.parent.clone()]));
        out.fields
            .push(Field::line(b"name", vec![self.name.clone()]));
        out.fields
            .push(Field::line(b"description", vec![self.description.clone()]));
        out.fields
            .push(Field::line(b"minting", vec![self.minting.clone()]));
        for l in &self.fields {
            out.fields.push(Field::line(b"fields", vec![l.clone()]));
        }
        for l in &self.moves {
            out.fields.push(Field::line(b"moves", vec![l.clone()]));
        }
        if let Some(r) = &self.remove {
            out.fields.push(Field::line(b"remove", vec![r.clone()]));
        }
        for name in MECHANICAL {
            if let Some(f) = self.mechanical.iter().find(|f| f.name == name) {
                out.fields.push(f.clone());
            }
        }
        out.emit(&[])
    }

    /// This declaration's key in its module namespace: `_decl/<name>` at the top level,
    /// `_decl/<parent-path>/<name>` for a child.
    ///
    /// # Errors
    ///
    /// Returns `ERR_SCHEMA_VIOLATION` with `DeclarationPathShape` when a parent or name segment
    /// is not a valid key segment.
    pub fn key(&self) -> Result<Vec<u8>, StoreTextError> {
        declaration_key(&self.parent, &self.name)
    }

    /// This declaration's trace key for a change in place replacing `version`.
    ///
    /// # Errors
    ///
    /// As [`DeclarationRecord::key`].
    pub fn trace_key(&self, version: u64) -> Result<Vec<u8>, StoreTextError> {
        Ok(declaration_trace_key(&self.key()?, version))
    }
}

fn check_path(parent: &[u8], name: &[u8]) -> Result<(), StoreTextError> {
    if !seg_ok(name) {
        return Err(StoreTextError::new(
            ERR_SCHEMA_VIOLATION,
            StoreTextKind::DeclarationPathShape {
                value: name.to_vec(),
            },
        ));
    }
    if !parent.is_empty() {
        for seg in parent.split(|&c| c == b'/') {
            if !seg_ok(seg) {
                return Err(StoreTextError::new(
                    ERR_SCHEMA_VIOLATION,
                    StoreTextKind::DeclarationPathShape {
                        value: parent.to_vec(),
                    },
                ));
            }
        }
    }
    Ok(())
}

/// The declaration record key for a container under `parent` (empty at the top level) named
/// `name`: `_decl/<name>` or `_decl/<parent-path>/<name>`.
///
/// # Errors
///
/// Returns `ERR_SCHEMA_VIOLATION` with `DeclarationPathShape` for a bad path segment.
pub fn declaration_key(parent: &[u8], name: &[u8]) -> Result<Vec<u8>, StoreTextError> {
    check_path(parent, name)?;
    let mut out = DECL_AREA.to_vec();
    out.push(b'/');
    if !parent.is_empty() {
        out.extend_from_slice(parent);
        out.push(b'/');
    }
    out.extend_from_slice(name);
    Ok(out)
}

/// The parent path and name a declaration key names: `_decl/<name>` gives `("", name)` and
/// `_decl/<parent-path>/<name>` gives `(parent-path, name)`; `None` outside the `_decl` area.
pub fn parse_declaration_key(key: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let rest = key.strip_prefix(b"_decl/")?;
    let segs: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
    if segs.is_empty() || segs.iter().any(|s| s.is_empty()) {
        return None;
    }
    let name = segs.last()?.to_vec();
    let parent = if segs.len() == 1 {
        Vec::new()
    } else {
        segs[..segs.len() - 1].join(&b'/')
    };
    Some((parent, name))
}

/// The store module's old declaration address `containers/<name>` read as its declaration key
/// `_decl/<name>`; `None` for any other address.
pub fn store_alias_key(address: &[u8]) -> Option<Vec<u8>> {
    let rest = address.strip_prefix(b"containers/")?;
    if rest.is_empty() || rest.contains(&b'/') {
        return None;
    }
    let mut out = DECL_AREA.to_vec();
    out.push(b'/');
    out.extend_from_slice(rest);
    Some(out)
}

/// The key a read of a declaration address resolves to in `module`'s namespace: the store
/// module's `containers/<name>` maps to `_decl/<name>`, and a `_decl/...` key names itself.
pub fn declaration_read_key(module: &[u8], address: &[u8]) -> Option<Vec<u8>> {
    if module == b"store" {
        if let Some(k) = store_alias_key(address) {
            return Some(k);
        }
    }
    if address.starts_with(b"_decl/") && parse_declaration_key(address).is_some() {
        return Some(address.to_vec());
    }
    None
}

/// The trace key for a change in place of the declaration record at `key` replacing `version`:
/// `_trace/<declaration key>/<version>`.
pub fn declaration_trace_key(key: &[u8], version: u64) -> Vec<u8> {
    let mut out = TRACE_AREA.to_vec();
    out.push(b'/');
    out.extend_from_slice(key);
    out.push(b'/');
    out.extend_from_slice(version.to_string().as_bytes());
    out
}

/// Names are unique per parent in a module: a list of declaration records holding two with the
/// same module, parent, and name refuses.
///
/// # Errors
///
/// Returns `ERR_ENTITY_EXISTS` with `DeclarationDuplicate` naming the repeated identity.
pub fn check_unique_per_parent(decls: &[DeclarationRecord]) -> Result<(), StoreTextError> {
    for (i, a) in decls.iter().enumerate() {
        for b in &decls[i + 1..] {
            if a.module == b.module && a.parent == b.parent && a.name == b.name {
                return Err(StoreTextError::new(
                    ERR_ENTITY_EXISTS,
                    StoreTextKind::DeclarationDuplicate {
                        module: a.module.clone(),
                        parent: a.parent.clone(),
                        name: a.name.clone(),
                    },
                ));
            }
        }
    }
    Ok(())
}
