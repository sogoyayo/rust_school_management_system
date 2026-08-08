//! Pure types and rules. No I/O, no global state, no clock.
//!
//! Everything here is a plain value that can be constructed in a test in one
//! line, which is why the domain carries a 100% coverage target.

pub mod attempt;
pub mod course;
pub mod grade;
pub mod ids;
pub mod people;
pub mod question;
pub mod validation;
