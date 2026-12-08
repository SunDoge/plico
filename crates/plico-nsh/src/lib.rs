//! Plico immediate declarations projected to NSH's native element tree.
//!
//! The application keeps an ordinary [`plico_tree::Tree`] and [`plico_tree::TreeView`].
//! NSH owns reconciliation, Taffy layout, native text, painting and windows;
//! this crate does not use Plico's renderer or layout backends.

mod projection;
mod style;

pub use projection::{Adapter, Error};

#[cfg(feature = "native")]
pub mod native;
