//! The city itself: how big it is, what is solid, and what every surface looks like.
//!
//! Nothing here knows about graphics. The same input always produces the same bytes, because
//! every player explores the same city and saves only store differences from it.

pub mod build;
pub mod city;
pub mod edits;
pub mod measure;
pub mod piece;
pub mod power;
pub mod rng;
pub mod stops;
pub mod stream;
pub mod styles;

pub use edits::{Change, Edits, Kind, PartId};
pub use measure::{CUBIT, STADION};
pub use piece::{Piece, Shape};
pub use power::Power;
pub use stream::{generate, wanted, wants, ChunkGeometry, ChunkId, TIERS};
pub use styles::{props, Style};
