use std::fmt;
use std::path::Path;

#[derive(Debug)]
pub enum KitError {
    /// Bad input, refused operation, unreadable config (exit 2).
    User(String),
    /// A file changed on disk while we worked (exit 3).
    Conflict(String),
    /// Unexpected I/O failure (exit 1).
    Io(String),
    /// The user pressed Ctrl+C in the TUI (exit 130, no message).
    Interrupted,
}

pub type Result<T> = std::result::Result<T, KitError>;

impl KitError {
    pub fn exit_code(&self) -> i32 {
        match self {
            KitError::User(_) => 2,
            KitError::Conflict(_) => 3,
            KitError::Io(_) => 1,
            KitError::Interrupted => 130,
        }
    }
    pub fn io(path: &Path, e: std::io::Error) -> KitError {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            KitError::User(format!("permission denied: {}", path.display()))
        } else {
            KitError::Io(format!("{}: {}", path.display(), e))
        }
    }
}

impl fmt::Display for KitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KitError::User(s) | KitError::Conflict(s) | KitError::Io(s) => write!(f, "{s}"),
            KitError::Interrupted => write!(f, "interrupted"),
        }
    }
}
impl std::error::Error for KitError {}
