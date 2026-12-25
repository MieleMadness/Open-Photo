//! Stable failures for genealogy storage and its commands.
//!
//! Every message is a fixed sentence. SQLite, Windows and other modules can put
//! a full local path in their error text, so that text is never carried here.
use rusqlite::ErrorCode;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    WorkspaceChanged,
    WorkspaceUnavailable,
    NoTree,
    TreeExists,
    NewerDatabase,
    UnreadableDatabase,
    RecoveryFiles,
    Busy,
    InvalidRecord,
    RecordChanged,
    InvalidSnapshot,
    OtherWorkspace,
    DestinationUnavailable,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Error {
    pub(super) code: Code,
    pub(super) message: &'static str,
}

impl Error {
    pub(super) const BUSY: Self = Self::new(
        Code::Busy,
        "Another Open-Photo task or window is using this data. Try again shortly.",
    );
    pub(super) const UNREADABLE: Self = Self::new(
        Code::UnreadableDatabase,
        "This family tree could not be read. The file was kept. Move it aside before restoring a snapshot.",
    );
    pub(super) const CHANGED: Self = Self::new(
        Code::WorkspaceChanged,
        "The workspace or its settings changed during this request. Nothing was saved. Reopen Family Tree.",
    );
    pub(super) const DESTINATION: Self = Self::new(
        Code::DestinationUnavailable,
        "The snapshot could not be saved there. Choose a new filename in an existing folder.",
    );
    pub(super) const FAILED: Self =
        Self::new(Code::Failed, "Family Tree could not finish this request.");

    pub(super) const fn new(code: Code, message: &'static str) -> Self {
        Self { code, message }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::BUSY,
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => Self::UNREADABLE,
            Some(ErrorCode::ConstraintViolation) => Self::new(
                Code::InvalidRecord,
                "Use a name of 1 to 200 characters, shorten long text and choose records from this family tree.",
            ),
            // The schema, owner and integrity checks report a mismatch this way.
            None if matches!(
                error,
                rusqlite::Error::InvalidQuery | rusqlite::Error::QueryReturnedNoRows
            ) =>
            {
                Self::UNREADABLE
            }
            _ => Self::FAILED,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::FAILED
    }
}

/// Shared settings and output helpers return text. Only a lock is recognized.
impl From<String> for Error {
    fn from(text: String) -> Self {
        if text.contains("database is locked") {
            Self::BUSY
        } else {
            Self::FAILED
        }
    }
}
