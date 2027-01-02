//! What a memory is, how it is found and who may see it.
//!
//! No disk, network, clock or randomness here: the caller provides them. That
//! keeps the rules testable and lets other programs embed them.
#![forbid(unsafe_code)]

pub mod attached;
pub mod base64;
pub mod event;
pub mod index;
pub mod json;
pub mod meaning;
pub mod passages;
pub mod query;
pub mod secret;
pub mod similar;
pub mod skill;
pub mod store;
pub mod text;
pub mod time;

pub use attached::Attached;
pub use event::{Body, Event, Folder, Id, Mark, Note, Origin, Used, VersionId};
pub use secret::Secret;
pub use skill::{Skill, Use};
pub use store::{Access, Aging, Draft, Filter, Found, Source, Store, Strength};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Invalid(String),
    NotFound(String),
    Ambiguous(String),
    Denied(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Invalid(m) => f.write_str(m),
            Error::NotFound(id) => write!(f, "{id} not found"),
            Error::Ambiguous(id) => write!(f, "{id} matches more than one memory, use more characters"),
            Error::Denied(m) => write!(f, "not allowed: {m}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}
