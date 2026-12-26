//! Structures with their tables, and the changes to columns that they offer: deleting them and
//! giving them another type.

mod arrange;
pub mod controller;
mod model;
mod service;

#[cfg(test)]
pub use {
    model::TypeChange,
    service::{change_type, drop_column},
};
