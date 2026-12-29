use ritmo_core::DomainError;
use thiserror::Error;

/// Failures of a storage adapter. Whatever the variant, nothing was written.
#[derive(Debug, Error)]
pub enum RepositoryError {
    /// The record is missing or is not at the revision the caller read.
    #[error("the record changed or no longer exists")]
    Conflict,
    /// The database was written by a newer version of Ritmo.
    #[error("the database schema ({found}) is newer than the supported one ({supported})")]
    NewerSchema { found: i64, supported: i64 },
    /// Stored data does not respect the domain rules, or it is not a Ritmo database.
    #[error("invalid stored data: {0}")]
    Corrupt(String),
    #[error("storage failure: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error("the record does not exist")]
    NotFound,
    #[error("there is nothing to undo")]
    NothingToUndo,
}
