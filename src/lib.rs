//! Library entry point.

// Metadata fields and compatibility helpers are intentionally retained even
// when the current renderer does not consume them.
#![allow(dead_code)]

pub mod cli;
pub mod database;
pub mod diagnostics;
pub mod geometry;
pub mod image_util;
pub mod level;
pub mod lingo;
pub mod render;
pub mod util;
