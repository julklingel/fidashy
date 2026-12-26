//! Answers questions about a table in words. The AI model only picks one of a few actions
//! (`action.rs`). The numbers come from DuckDB, and the model never sees or writes them.

mod action;
pub mod controller;
mod model;
mod profile;
mod query;
mod service;

pub use controller::Profiles;
