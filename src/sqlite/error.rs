use std::num::{ParseFloatError, ParseIntError};

use crate::sqlx_types::SqlxError;

/// This type simplifies error handling
pub type DiscoveryResult<T> = Result<T, SqliteDiscoveryError>;

/// All the errors that can be encountered when using this module
#[derive(Debug)]
pub enum SqliteDiscoveryError {
    /// An error parsing a string from the result of an SQLite query into an rust-language integer
    ParseIntError,
    /// An error parsing a string from the result of an SQLite query into an rust-language float
    ParseFloatError,
    /// The target index was not found
    IndexNotFound(String),
    /// A foreign key refers to the primary key of its parent table implicitly,
    /// but that primary key is missing or has a different number of columns
    ForeignKeyMismatch {
        /// The table that has the foreign key
        table: String,
        /// The parent table that the foreign key refers to
        parent: String,
    },
    /// The error as defined in [SqlxError]
    SqlxError(SqlxError),
}

impl From<ParseIntError> for SqliteDiscoveryError {
    fn from(_: ParseIntError) -> Self {
        SqliteDiscoveryError::ParseIntError
    }
}

impl From<ParseFloatError> for SqliteDiscoveryError {
    fn from(_: ParseFloatError) -> Self {
        SqliteDiscoveryError::ParseFloatError
    }
}

impl From<SqlxError> for SqliteDiscoveryError {
    fn from(error: SqlxError) -> Self {
        SqliteDiscoveryError::SqlxError(error)
    }
}

impl std::error::Error for SqliteDiscoveryError {}

impl std::fmt::Display for SqliteDiscoveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            SqliteDiscoveryError::ParseIntError => write!(f, "Parse Integer Error"),
            SqliteDiscoveryError::ParseFloatError => write!(f, "Parse Float Error"),
            SqliteDiscoveryError::IndexNotFound(index) => write!(f, "Index Not Found: {index}"),
            SqliteDiscoveryError::ForeignKeyMismatch { table, parent } => write!(
                f,
                "Foreign Key Mismatch: {table} does not match the primary key of {parent}"
            ),
            SqliteDiscoveryError::SqlxError(e) => write!(f, "SQLx Error: {e:?}"),
        }
    }
}
