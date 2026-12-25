//! Serves the rows of a table page by page, sorted and filtered.

pub mod controller;
mod model;
mod service;

pub use service::{Views, close_all};
