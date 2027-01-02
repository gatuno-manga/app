//! The document parser of a text chapter (#477): one fixture per block and span kind for each
//! format, the depth cap and the size limit, and the properties that no input breaks.

pub mod common;
pub mod formats;
pub mod limits;
mod position;
pub mod properties;
pub mod references;
