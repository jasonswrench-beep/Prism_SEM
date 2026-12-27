//! The Prism SEM engine.
//!
//! It reads data files into datasets, fits structural equation models to them, and returns each result as a
//! [`result::ResultBundle`]: tables, case accounting, diagnostics, and named fields that the results paragraph is
//! filled from.
//!
//! The engine began as the structural equation modeling part of Prism Statistics 1.1.0 (Apache-2.0, the same owner),
//! and keeps that program's module layout so a fix made in one can be carried to the other. See NOTICE.

pub mod analysis;
pub mod apa;
pub mod chart;
mod codebook;
pub mod dates;
pub mod error;
mod health;
pub mod import;
pub mod job;
pub mod limits;
pub mod model;
pub mod result;
pub mod statfile;
pub mod templates;
pub mod transform;
pub mod xlsx;

pub use error::{Error, Result};
pub use model::{Column, Dataset, Measure, ValueLabel, Variable};
pub use result::ResultBundle;
