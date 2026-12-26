//! The crate-wide error type.

use std::fmt;

/// Everything that can go wrong in agent-deck.
#[derive(Debug)]
pub enum Error {
    /// Bad command line. The text is shown to the user as is.
    Usage(String),
    /// A command ran but could not do its job. The text is shown as is.
    Failed(String),
    /// A filesystem or process call failed.
    Io(std::io::Error),
}

/// Result alias using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(msg) | Self::Failed(msg) => f.write_str(msg),
            Self::Io(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Usage(_) | Self::Failed(_) => None,
            Self::Io(err) => Some(err),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_displays_its_message() {
        assert_eq!(Error::Usage("bad".into()).to_string(), "bad");
    }

    #[test]
    fn io_error_converts() {
        let err: Error = std::io::Error::other("boom").into();
        assert_eq!(err.to_string(), "boom");
    }
}
