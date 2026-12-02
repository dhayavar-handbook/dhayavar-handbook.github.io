//! Non-fatal findings collected while building the dataset.

use thiserror::Error;

/// A problem worth reporting that does not stop the build.
///
/// Later pipeline stages add variants, hence `non_exhaustive`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Warning {
    /// The same id was defined more than once for one kind of record
    /// (for example in two monster files). All copies are kept.
    ///
    /// `files` lists the file of every copy in load order (relative to `res`,
    /// for example `raw/monsterlist_brimhaven.json`), so callers can tell which
    /// copy came from where. A file repeats if it holds the id twice.
    #[error("duplicate {kind} id `{id}` in {}", files.join(", "))]
    DuplicateId { kind: &'static str, id: String, files: Vec<String> },
}
