//! Creates linked tables out of existing ones and changes which columns they link.

pub mod controller;
mod service;

#[cfg(test)]
pub use service::create;
