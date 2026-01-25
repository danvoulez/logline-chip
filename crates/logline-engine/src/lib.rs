//! logline-engine
//!
//! Single dispatch/execute boundary for CLI/API/MCP.
//!
//! ## Chip is Law
//!
//! All execution flows through ChipRuntime. The Engine is a thin wrapper
//! that loads contracts, converts them to chips, and delegates to ChipRuntime.
//! There is NO bypass path.

#![forbid(unsafe_code)]

pub mod chip;
pub mod chip_runtime;
pub mod engine;
pub mod handlers;
pub mod policy;
pub mod ship;

#[cfg(test)]
mod policy_tests;

pub use chip::*;
pub use chip_runtime::*;
pub use engine::*;
pub use handlers::*;
pub use policy::*;
pub use ship::*;
