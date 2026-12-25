//! Changes the columns of a table: deleting them and giving them another type.

pub mod controller;
mod model;
mod service;

#[cfg(test)]
pub use {
    model::TypeChange,
    service::{change_type, drop_column},
};
