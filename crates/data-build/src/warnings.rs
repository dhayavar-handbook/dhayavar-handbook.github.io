//! Non-fatal findings collected while building the dataset.

use thiserror::Error;

/// A problem worth reporting that does not stop the build.
///
/// Later pipeline stages add variants, hence `non_exhaustive`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Warning {
    /// The same id was defined more than once for one kind of record
    /// (for example in two monster files). The loader keeps all copies; linking
    /// keeps the last one in load order and drops the others.
    ///
    /// `files` lists the file of every copy in load order (relative to `res`,
    /// for example `raw/monsterlist_brimhaven.json`), so callers can tell which
    /// copy came from where. A file repeats if it holds the id twice.
    #[error("duplicate {kind} id `{id}` in {}", files.join(", "))]
    DuplicateId { kind: &'static str, id: String, files: Vec<String> },

    /// `count` conversation phrase ids are defined more than once. The game
    /// data has many of these on purpose, so linking reports them as one
    /// warning instead of one [`Warning::DuplicateId`] each (the last copy wins).
    #[error("{count} duplicate phrase ids (last copy kept)")]
    DuplicatePhrases { count: usize },

    /// A record refers to an id that does not exist; the reference is skipped.
    #[error("{from_kind} `{from_id}` refers to missing {to_kind} `{to_id}`")]
    UnresolvedRef { from_kind: &'static str, from_id: String, to_kind: &'static str, to_id: String },

    /// A chance that is neither a percentage nor a ratio like `1/10`; the
    /// entry is kept with a chance of 0.
    #[error("{from_kind} `{from_id}` has unreadable chance `{chance}`")]
    InvalidChance { from_kind: &'static str, from_id: String, chance: String },
}
