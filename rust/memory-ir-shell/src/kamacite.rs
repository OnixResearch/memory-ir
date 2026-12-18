/// Bounded codec limits and panic-free decoding of untrusted packed bytes.
pub mod codec;
/// Adapter-owned error categories.
pub mod error;
/// Canonical payload-family projection operations.
pub mod families;
pub(crate) mod map;
/// Canonical wire records and observed projection artifacts.
pub mod model;
/// Canonical projection and verification operations.
pub mod project;
