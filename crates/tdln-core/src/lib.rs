//! tdln-core
//!
//! Rust implementation of the "TDLN Core Specification v0.1" included in the
//! provided document.
//!
//! This crate provides:
//! - A small TDLN AST
//! - Canonicalization + stable hashing
//! - A restricted DSL parser (`ctx.*` expressions)
//! - A tiny evaluator for expressions
//! - Proof objects for translation

#![forbid(unsafe_code)]

pub mod ast;
pub mod canon;
pub mod dsl;
pub mod eval;
pub mod kernel;
pub mod ledger;
pub mod proof;

pub use ast::*;
pub use canon::*;
pub use dsl::*;
pub use eval::*;
pub use kernel::*;
pub use ledger::*;
pub use proof::*;
