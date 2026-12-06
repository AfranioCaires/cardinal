//! Tools to measure Cardinal's performance for the release QA, with no UI dependency.
//!
//! - [`stats`]: frame-time statistics and the CSV and text reports.
//! - [`process`]: the memory and CPU use of the running process.
//! - [`capture`]: the pixels of one of the process's windows, for screenshots.
//! - [`generate`]: large `.cardinal` projects to load the app with.
//!
//! The app records frames and drives its scenarios behind its `perf` feature; everything testable lives here.

pub mod capture;
pub mod generate;
pub mod process;
pub mod stats;
