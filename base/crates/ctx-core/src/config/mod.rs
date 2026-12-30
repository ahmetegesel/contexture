//! The configuration family decided and answered: the builtin schemas' data, the workspace
//! schema files and the configuration text the core lacks by path, the warnings in their order,
//! and the answers the app makes today's bytes of. The core composes no sentence: a refusal is a
//! kind with its values, rendered by the one renderer in the record crate.

pub mod assembly;
pub mod schema;
mod text;

use crate::contract::{
    Answer, Bytes, Code, Data, Decision, Plan, Refusal, RefusalKind, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
};
use crate::job::{ConfigGet, ConfigLoad, ConfigSchema, ConfigWrite};

use assembly::Stop;

/// The configuration's place and the raw folder listings the app read at its edge: the drawer's
/// path relative to the workspace root, the official catalog's address, the module folders, the
/// driver folders, the install record names, and the binary's own tables (its builtin module
/// names and its reserved module names). The core filters the names and names every file it asks
/// for; none of these values is a read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigPlace {
    pub drawer: Bytes,
    pub official: Bytes,
    pub modules: Vec<Bytes>,
    pub extension_modules: Vec<Bytes>,
    pub driver_dirs: Vec<Bytes>,
    pub state_names: Vec<Bytes>,
    pub builtin_modules: Vec<Bytes>,
    pub reserved_names: Vec<Bytes>,
}

/// Where an effective value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigSource {
    Config,
    Default,
}

impl ConfigSource {
    pub fn as_bytes(&self) -> &'static [u8] {
        match self {
            ConfigSource::Config => b"config",
            ConfigSource::Default => b"default",
        }
    }
}

/// One effective configuration entry, its value and where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigEntry {
    pub ns: Bytes,
    pub key: Bytes,
    pub full_key: Bytes,
    pub alias: Option<Bytes>,
    pub value: Bytes,
    pub typ: Bytes,
    pub source: ConfigSource,
}

/// One key of a schema group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigKeyRow {
    pub key: Bytes,
    pub full_key: Bytes,
    pub presence: Bytes,
    pub typ: Bytes,
    pub one_of: Option<Bytes>,
    pub min: Option<Bytes>,
    pub max: Option<Bytes>,
    pub default: Option<Bytes>,
    pub description: Bytes,
}

/// One namespace's declared schema: the alias a renamed extension module was installed under and
/// the package it came from, empty when it was not renamed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigSchemaGroup {
    pub ns: Bytes,
    pub alias: Option<Bytes>,
    pub pkg: Option<Bytes>,
    pub keys: Vec<ConfigKeyRow>,
}

/// A configuration warning as data, in the order the reader meets it. The app makes the bytes
/// with its own label: the first three carry the fixed `config:` label, the rest the verb's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigWarning {
    MalformedLine { line: usize },
    EmptyKey { line: usize },
    MalformedQuotedValue { key: Bytes, line: usize },
    LegacyStorage,
    LegacyKey { key: Bytes },
    UndeclaredKey { key: Bytes },
}

impl ConfigWarning {
    /// Whether today's line opens with the fixed `config:` label rather than the verb's.
    pub fn fixed_config_label(&self) -> bool {
        matches!(
            self,
            ConfigWarning::MalformedLine { .. }
                | ConfigWarning::EmptyKey { .. }
                | ConfigWarning::MalformedQuotedValue { .. }
        )
    }
}

/// The configuration family's refusals: the function that refuses, its code, and the kind with
/// its named values. No field holds bytes the core composed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigKind {
    UnknownNamespace {
        namespace: Bytes,
    },
    DriverCollision {
        driver: Bytes,
        key: Bytes,
    },
    SchemaUnreadable {
        scope: Option<Bytes>,
    },
    SchemaNul {
        scope: Option<Bytes>,
    },
    Schema {
        scope: Option<Bytes>,
        kind: schema::SchemaKind,
    },
    ConfigUnreadable,
    ConfigNul,
    ConfigNotUtf8,
    ConfigMalformedQuoted {
        key: Bytes,
        line: usize,
    },
    LoadPackageRetired {
        key: Bytes,
        warnings: Vec<ConfigWarning>,
    },
    GetPackageRetired,
    GetExtensionManaged,
    GetCatalogManaged,
    GetNeedsDot {
        key: Bytes,
    },
    GetMalformed {
        key: Bytes,
    },
    GetUnknownKey {
        key: Bytes,
    },
    GetUnset {
        key: Bytes,
    },
    /// A set or unset whose key is empty, the writer's first check.
    WriteKeyEmpty {
        key: Bytes,
    },
    /// A set or unset whose key carries the writer's plain fault.
    WriteKeyPlain {
        key: Bytes,
        fault: PlainFault,
    },
    /// A set or unset whose key breaks the writer's shape rule.
    WriteKeyMalformed {
        key: Bytes,
    },
    /// A set whose value is empty, the writer's check.
    WriteValueEmpty {
        key: Bytes,
    },
    /// A set whose value carries the writer's plain fault.
    WriteValuePlain {
        key: Bytes,
        fault: PlainFault,
    },
    /// A set or unset of a key its namespace does not declare.
    WriteUnknownKey {
        key: Bytes,
    },
    /// An unset of a key its schema declares required.
    WriteRequiredUnset {
        key: Bytes,
    },
    /// A set whose value breaks its declared type, the schema's class.
    WriteValueSchema {
        key: Bytes,
        fault: schema::ValueFault,
    },
    /// A set whose value breaks the plain rule its type still carries.
    WriteValueInvalid {
        key: Bytes,
        fault: schema::ValueFault,
    },
    /// storage.driver is the driver extension lifecycle's, never a plain setting.
    HookDriverManaged,
    /// The storage is being moved, so the setting must wait for its end.
    HookMoveHeld,
    /// The declaration listing the hook reads failed.
    HookListingFailed {
        driver: Bytes,
    },
    /// The driver declares the key and holds data in a namespace.
    HookHoldsData {
        key: Bytes,
        driver: Bytes,
        pkg: Bytes,
    },
    /// One namespace's listing through the driver answered no key list.
    HookNamespaceNoKeys {
        namespace: Bytes,
        driver: Bytes,
    },
}

/// The writer's plain rule over a key or a value: a carriage return, a newline, or bytes that
/// are not UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlainFault {
    CarriageReturn,
    Newline,
    NotUtf8,
}

impl ConfigKind {
    /// The code today's line ends with and the exit class it takes, the malformed quoted value's
    /// two cases excepted by the app where today's code word and exit code disagree.
    pub fn code(&self) -> Code {
        match self {
            ConfigKind::UnknownNamespace { .. } => ERR_ENTITY_NOT_FOUND,
            ConfigKind::DriverCollision { .. }
            | ConfigKind::SchemaNul { .. }
            | ConfigKind::Schema { .. }
            | ConfigKind::ConfigMalformedQuoted { .. }
            | ConfigKind::LoadPackageRetired { .. }
            | ConfigKind::GetPackageRetired
            | ConfigKind::GetExtensionManaged
            | ConfigKind::GetCatalogManaged
            | ConfigKind::GetNeedsDot { .. }
            | ConfigKind::GetMalformed { .. }
            | ConfigKind::WriteKeyEmpty { .. }
            | ConfigKind::WriteKeyPlain { .. }
            | ConfigKind::WriteKeyMalformed { .. }
            | ConfigKind::WriteValueEmpty { .. }
            | ConfigKind::WriteValuePlain { .. }
            | ConfigKind::WriteValueInvalid { .. }
            | ConfigKind::HookDriverManaged
            | ConfigKind::HookHoldsData { .. } => ERR_INVALID_ARGUMENT,
            ConfigKind::SchemaUnreadable { .. }
            | ConfigKind::ConfigUnreadable
            | ConfigKind::ConfigNul
            | ConfigKind::ConfigNotUtf8
            | ConfigKind::HookListingFailed { .. }
            | ConfigKind::HookNamespaceNoKeys { .. } => ERR_STORAGE_READ,
            ConfigKind::HookMoveHeld => storage_locked_code(),
            ConfigKind::GetUnknownKey { .. }
            | ConfigKind::WriteUnknownKey { .. }
            | ConfigKind::WriteRequiredUnset { .. }
            | ConfigKind::WriteValueSchema { .. } => schema_code(),
            ConfigKind::GetUnset { .. } => ERR_ENTITY_NOT_FOUND,
        }
    }

    /// The schema label's scope, inside the label's parentheses; none for a label without one.
    pub fn scope(&self) -> Option<&[u8]> {
        match self {
            ConfigKind::SchemaUnreadable { scope }
            | ConfigKind::SchemaNul { scope }
            | ConfigKind::Schema { scope, .. } => scope.as_deref(),
            _ => None,
        }
    }

    /// The warnings the refusal carries before its line: the package retirement follows the
    /// configuration text's own warnings, as today's reader printed them before it refused.
    pub fn warnings(&self) -> &[ConfigWarning] {
        match self {
            ConfigKind::LoadPackageRetired { warnings, .. } => warnings,
            _ => &[],
        }
    }

    /// Whether today's line opens with the fixed `config:` label rather than the verb's.
    pub fn fixed_config_label(&self) -> bool {
        matches!(
            self,
            ConfigKind::ConfigUnreadable
                | ConfigKind::ConfigNul
                | ConfigKind::ConfigNotUtf8
                | ConfigKind::ConfigMalformedQuoted { .. }
                | ConfigKind::WriteKeyEmpty { .. }
                | ConfigKind::WriteKeyPlain { .. }
                | ConfigKind::WriteKeyMalformed { .. }
                | ConfigKind::WriteValueEmpty { .. }
                | ConfigKind::WriteValuePlain { .. }
        )
    }
}

/// The configuration schema's own code, outside the core's code table.
const fn schema_code() -> Code {
    Code::new(b"ERR_SCHEMA_VIOLATION")
}

/// The storage lock's code, outside the core's code table.
const fn storage_locked_code() -> Code {
    Code::new(b"ERR_STORAGE_LOCKED")
}

fn refused(function: crate::contract::Function, kind: ConfigKind) -> Decision {
    Decision::refused(Refusal::new(
        function,
        kind.code(),
        RefusalKind::Config { kind },
    ))
}

/// ctx config load: the effective configuration's decision.
pub fn decide_load(job: &ConfigLoad, data: &Data) -> Decision {
    match assembly::loaded(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(Stop::Lack(lack)) => Decision::Lacked(lack),
        Err(Stop::Refuse(kind)) => refused(crate::contract::Function::ConfigLoad, *kind),
        Err(Stop::Refused(r)) => Decision::Refused(r),
    }
}

pub fn answer_load(job: &ConfigLoad, data: &Data) -> Option<Answer> {
    let (entries, warnings) = assembly::loaded(job, data).ok()?;
    Some(Answer::ConfigLoaded { entries, warnings })
}

/// ctx config get: one value's decision.
pub fn decide_get(job: &ConfigGet, data: &Data) -> Decision {
    match assembly::got(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(Stop::Lack(lack)) => Decision::Lacked(lack),
        Err(Stop::Refuse(kind)) => refused(crate::contract::Function::ConfigGet, *kind),
        Err(Stop::Refused(r)) => Decision::Refused(r),
    }
}

pub fn answer_get(job: &ConfigGet, data: &Data) -> Option<Answer> {
    Some(Answer::ConfigGot {
        value: assembly::got(job, data).ok()?,
    })
}

/// ctx config schema: the declared schemas' decision.
pub fn decide_schema(job: &ConfigSchema, data: &Data) -> Decision {
    match assembly::listed(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(Stop::Lack(lack)) => Decision::Lacked(lack),
        Err(Stop::Refuse(kind)) => refused(crate::contract::Function::ConfigSchema, *kind),
        Err(Stop::Refused(r)) => Decision::Refused(r),
    }
}

pub fn answer_schema(job: &ConfigSchema, data: &Data) -> Option<Answer> {
    Some(Answer::ConfigSchemas {
        groups: assembly::listed(job, data).ok()?,
    })
}

/// The function a set or unset's refusal names: the unset when it carries no value.
pub fn write_function(job: &ConfigWrite) -> crate::contract::Function {
    if job.value.is_none() {
        crate::contract::Function::ConfigUnset
    } else {
        crate::contract::Function::ConfigSet
    }
}

/// A configuration set or unset: the configuration file's whole new text, or no write when an
/// unset finds no line of its key.
pub fn decide_write(job: &ConfigWrite, data: &Data) -> Decision {
    match assembly::written(job, data) {
        Ok(w) => Decision::Planned(w.plan),
        Err(Stop::Lack(lack)) => Decision::Lacked(lack),
        Err(Stop::Refuse(kind)) => refused(write_function(job), *kind),
        Err(Stop::Refused(r)) => Decision::Refused(r),
    }
}

pub fn answer_write(job: &ConfigWrite, data: &Data) -> Option<Answer> {
    let w = assembly::written(job, data).ok()?;
    Some(Answer::ConfigWritten {
        dangling: w.dangling,
    })
}
