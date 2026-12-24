//! Reads CSV files and works out their structure.

pub mod controller;
mod detect;
mod model;
mod service;
mod sniff;

#[cfg(test)]
pub use service::{analyze_file, check_duplicates};
