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
    #[error("duplicate {kind} id `{id}`")]
    DuplicateId { kind: &'static str, id: String },
}
