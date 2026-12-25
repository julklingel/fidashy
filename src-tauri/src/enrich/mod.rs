//! Combines a staged dataset with a table that already exists in the database.

pub mod controller;
mod model;
mod service;

#[cfg(test)]
pub use {
    model::{AppendPlan, EnrichPlan, SharedValues},
    service::{append, enrich},
};
