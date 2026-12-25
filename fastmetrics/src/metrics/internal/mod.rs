//! Internal module tree for shared metric implementations.
//!
//! This is a private implementation detail and must not be considered stable API.

pub(crate) mod atomic;
pub(crate) mod histogram;
pub(crate) mod lazy;
pub(crate) mod number;
pub(crate) mod sealed;
