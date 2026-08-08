//! Rust School Management System — a multi-tenant, terminal-driven school
//! manager built on the standard library alone.
//!
//! Layering, top to bottom: [`cli`] owns the terminal, [`services`] own the
//! rules, [`registry`] owns the state, [`domain`] owns the types. Dependencies
//! point one way only, which is why every rule in the program can be tested
//! without a terminal attached.

pub mod app;
pub mod cli;
pub mod domain;
pub mod errors;
pub mod registry;
pub mod seed;
pub mod services;
