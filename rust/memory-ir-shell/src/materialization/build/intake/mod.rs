mod consume;
#[cfg(unix)]
mod directory;
mod guard;
#[cfg(unix)]
mod regular;
mod storage;

pub use consume::load;
#[cfg(unix)]
pub use directory::{FileFailure, LocalReader, ProductFile};
pub use guard::{ContentAccessPort, ContentLease};
pub use storage::{
    LoadAttempt, LoadError, Loaded, ProductBytes, ProductReadPort, Returned, Transfer,
};
