//! The tables in the database: what exists, creating, renaming and deleting.

pub mod controller;
mod model;
mod service;

#[cfg(test)]
pub use service::create_table;
