//! The store module's verbs answered in process: the container declaration grammar, the
//! typed record validator over a declaration, and each verb's arguments, refusals, and exit
//! codes as its script had them. The engine's builtin table runs these when the binary
//! carries them, so a drawer with no scripts answers every store verb.

pub mod check;
pub mod config;
pub mod declaration;
pub mod records;
pub mod search;
pub mod wire;
