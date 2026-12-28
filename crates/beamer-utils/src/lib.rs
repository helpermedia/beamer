//! Internal utilities for the Beamer audio plugin framework (AU and VST3).
//!
//! This crate provides low-level utilities shared between `beamer-core`,
//! `beamer-macros` and the bundler. It has zero external dependencies.
//!
//! # Usage
//!
//! This crate is an internal implementation detail and is not intended for direct
//! use by plugin authors. Use the `beamer` facade crate instead.
//!
//! # Contents
//!
//! - [`fnv1a_32`] - FNV-1a hash function
//! - [`fnv1a_31`] - the same hash in 31 bits, for the IDs of parameters
//!   and parameter groups
//! - [`web_ui`] - Where the web UI of a plugin comes from, for the export
//!   macro and the bundler
//! - [`bundle`] - The names of a plugin's bundles, for the export macro and
//!   the bundler
//! - [`color`] - The colors a `Config.toml` names, for the export macro
//!   and the bundler

pub mod bundle;
pub mod color;
pub mod hash;
pub mod web_ui;

pub use hash::{fnv1a_31, fnv1a_32};
