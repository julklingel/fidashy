//! The tables in the database: what exists, creating, renaming and deleting.

pub mod controller;
mod model;
mod service;

#[cfg(test)]
pub use {
    model::NewTable,
    service::{create_table, drop_table, list_tables, rename_table},
};
