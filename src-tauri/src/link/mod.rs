//! Creates linked tables out of existing ones and changes which columns they link.

pub mod controller;
mod service;
mod suggest;

#[cfg(test)]
pub use service::create;
