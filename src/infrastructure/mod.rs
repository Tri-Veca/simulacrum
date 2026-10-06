//! External systems the core simulation should not depend on.
//!
//! Anything related to the language model lives here and is never authoritative.

pub mod llm;
pub mod logging;
pub mod persistence;
