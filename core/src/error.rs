use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum Error {
    Io {
        path: Option<PathBuf>,
        source: io::Error,
    },
    Archive(String),
    Image {
        page: String,
        message: String,
    },
    NoImages,
    Cancelled,
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Error::Other(message.into())
    }

    pub fn archive(message: impl Into<String>) -> Self {
        Error::Archive(message.into())
    }

    pub fn image(page: impl Into<String>, message: impl Into<String>) -> Self {
        Error::Image {
            page: page.into(),
            message: message.into(),
        }
    }

    pub fn at(self, path: &Path) -> Self {
        match self {
            Error::Io { path: None, source } => Error::Io {
                path: Some(path.to_path_buf()),
                source,
            },
            other => other,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io {
                path: Some(path),
                source,
            } => write!(f, "{}: {source}", path.display()),
            Error::Io { path: None, source } => write!(f, "{source}"),
            Error::Archive(message) | Error::Other(message) => f.write_str(message),
            Error::Image { page, message } => write!(f, "{page}: {message}"),
            Error::NoImages => f.write_str("no JPEG, PNG, GIF or WebP images found"),
            Error::Cancelled => f.write_str("conversion stopped"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(source: io::Error) -> Self {
        Error::Io { path: None, source }
    }
}
