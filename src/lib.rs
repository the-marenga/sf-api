//! Parsing, modelling and simulation support for Shakes & Fidget game servers.
#![warn(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    missing_debug_implementations,
    clippy::pedantic,
    // missing_docs
)]
#![allow(
    clippy::redundant_closure_for_method_calls,
    clippy::wildcard_imports,
    clippy::too_many_lines,
    clippy::field_reassign_with_default,
    clippy::match_bool,
    clippy::chunks_exact_to_as_chunks
)]
#![deny(unsafe_code)]

/// Commands that can be sent to Shakes & Fidget game servers.
pub mod command;
/// Error and result types used across this crate.
pub mod error;
/// Types representing the parsed game state (character, inventory, dungeons,
/// etc.).
pub mod gamestate;
/// Parsing and decoding utilities for raw server response strings.
pub mod misc;
/// Lazy, typed access to raw server response values.
pub mod response;
/// Network session handling for communicating with game servers.
#[cfg(feature = "session")]
pub mod session;
/// Battle simulation for characters, dungeons, and pets.
#[cfg(feature = "simulation")]
pub mod simulate;
/// Single sign-on support.
#[cfg(feature = "sso")]
pub mod sso;

/// This is the numerical id of a player on a server. Note that in rare edge
/// cases this might be 0 (you are the first person to unlock the Dungeon. Who
/// do you fight?), but you can almost always expect this to be > 0
/// wherever found
pub type PlayerId = u32;

#[cfg(feature = "session")]
pub use session::SimpleSession;
