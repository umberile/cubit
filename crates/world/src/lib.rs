//! The city itself: how big it is, what is solid, and what every surface looks like.
//!
//! Nothing here knows about graphics. The same input always produces the same bytes, because
//! every player explores the same city and saves only store differences from it.

pub mod city;
pub mod facade;
pub mod measure;
pub mod piece;
pub mod rng;
pub mod stream;

pub use measure::{CUBIT, STADION};
pub use piece::{Material, Piece, Shape};
pub use stream::{generate, wanted, ChunkGeometry, ChunkId, TIERS};
