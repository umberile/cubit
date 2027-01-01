//! Sheer stone under round arches, in one hard light and a warm one. It took the calm of Monolith and
//! the arches and the glow of Basilica, and keeps the bridges and the sun of Engraving.
//!
//! Its statues are carved while the game is built (see `carve/`), and its stones are cut with templates
//! (see `masonry.rs`).

use super::{engraving, monolith, spirv, Look};
use crate::masonry::{archway, door, fluted, handrail, hinges, jamb, moulding, ring, squared, turned, Profile};
use crate::meshes::{Meshes, ShapeSet};
use cubit_world::Shape;

// Must match the slots in `crates/world/src/styles/engraving/tenebrae.rs`.
const VEILED: Shape = Shape(16);
const WEEPING: Shape = Shape(17);
const PLINTH: Shape = Shape(18);
const CORNICE: Shape = Shape(19);
const BALUSTER: Shape = Shape(20);
const FLUTED: Shape = Shape(21);
const JAMB: Shape = Shape(22);
const RAIL: Shape = Shape(23);
const DOOR: Shape = Shape(24);
const HINGES: Shape = Shape(25);

pub fn look() -> Look {
    Look {
        surface: spirv!("tenebrae_surface.frag"),
        air: spirv!("tenebrae_air.frag"),
        shafts: Some(spirv!("tenebrae_shafts.frag")),
        hand: Some(spirv!("tenebrae_hand.frag")),
        shapes,
        ..engraving::look()
    }
}

/// A statue, as it was carved.
macro_rules! stone {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".stone"))
    };
}

/// Engraving's, but everything that was made of stone is made again, and there are orbs.
fn shapes(m: &mut Meshes, set: &mut ShapeSet) {
    (engraving::look().shapes)(m, set);
    set.define_carved(m, engraving::ANGEL, stone!("praying"));
    set.define_carved(m, VEILED, stone!("veiled"));
    set.define_carved(m, WEEPING, stone!("weeping"));
    set.define_carved(m, engraving::COLOSSUS, stone!("giant"));
    set.define_carved(m, engraving::WING, stone!("wing"));
    set.define(m, engraving::ORB, |m| monolith::sphere(m, 128, 64));
    set.define_far(m, engraving::ORB, |m| monolith::sphere(m, 64, 32));

    set.define(m, engraving::ROUND, |m| archway(m, 36, true));
    set.define_far(m, engraving::ROUND, |m| archway(m, 14, false));
    set.define(m, JAMB, |m| jamb(m, true));
    set.define_far(m, JAMB, |m| jamb(m, false));
    set.define(m, Shape::ARCH, |m| ring(m, 72, true));
    set.define_far(m, Shape::ARCH, |m| ring(m, 32, false));
    set.define(m, FLUTED, |m| fluted(m, 24, 6));
    set.define_far(m, FLUTED, |m| fluted(m, 24, 2));
    for (shape, build) in [(PLINTH, squared as fn(&mut Meshes, &Profile)), (CORNICE, moulding), (RAIL, handrail)] {
        let profile = match shape {
            PLINTH => plinth,
            CORNICE => cornice,
            _ => rail,
        };
        set.define(m, shape, |m| build(m, &profile(5)));
        set.define_far(m, shape, |m| build(m, &profile(1)));
    }
    set.define(m, DOOR, |m| door(m, true));
    set.define_far(m, DOOR, |m| door(m, false));
    set.define(m, HINGES, |m| hinges(m, true));
    set.define_far(m, HINGES, |m| hinges(m, false));
    set.define(m, BALUSTER, |m| turned(m, &baluster(3), 14));
    set.define_far(m, BALUSTER, |m| turned(m, &Profile::from(0.7, -1.0).line(0.9, -0.4).line(0.45, 0.4).line(0.8, 1.0), 5));
}

/// (Half the width, Y). What a statue stands on, and upside down what a column carries.
fn plinth(cuts: usize) -> Profile {
    Profile::from(0.985, -1.0)
        .line(1.0, -0.985)
        .line(1.0, -0.74)
        .line(0.985, -0.725)
        .line(0.955, -0.725)
        .round_x(0.90, -0.66, cuts)
        .round_y(0.855, -0.585, cuts)
        .line(0.835, -0.585)
        .line(0.835, 0.585)
        .line(0.855, 0.60)
        .line(0.855, 0.63)
        .round_y(0.945, 0.76, cuts)
        .line(0.965, 0.76)
        .line(0.965, 0.965)
        .line(0.94, 1.0)
}

/// (Z, Y). A band along a wall that throws a shadow under it.
fn cornice(cuts: usize) -> Profile {
    Profile::from(-1.0, -1.0)
        .line(-0.42, -1.0)
        .line(-0.42, -0.72)
        .line(-0.34, -0.72)
        .line(-0.34, -0.50)
        .round_y(-0.10, -0.28, cuts)
        .round_x(0.10, -0.08, cuts)
        .line(0.16, -0.08)
        .line(0.16, 0.0)
        .line(0.56, 0.0)
        .line(0.56, 0.42)
        .line(0.62, 0.46)
        .round_y(0.94, 0.78, cuts)
        .line(1.0, 0.78)
        .line(1.0, 0.97)
        .line(0.97, 1.0)
        .line(-1.0, 1.0)
}

/// (Z, Y). Half of what a hand rests on.
fn rail(cuts: usize) -> Profile {
    Profile::from(0.0, -1.0)
        .line(0.62, -1.0)
        .line(0.62, -0.55)
        .round_y(0.90, -0.20, cuts)
        .line(1.0, -0.20)
        .line(1.0, 0.45)
        .round_y(0.55, 1.0, cuts)
        .line(0.0, 1.0)
}

/// (Radius, Y).
fn baluster(cuts: usize) -> Profile {
    Profile::from(0.92, -1.0)
        .line(0.92, -0.86)
        .round_y(0.66, -0.78, cuts)
        .line(0.50, -0.74)
        .round_x(0.98, -0.40, cuts + 2)
        .round_y(0.50, 0.10, cuts + 2)
        .line(0.40, 0.48)
        .line(0.60, 0.50)
        .round_x(0.72, 0.56, cuts)
        .round_y(0.60, 0.62, cuts)
        .line(0.42, 0.66)
        .round_y(0.80, 0.84, cuts)
        .line(0.92, 0.84)
        .line(0.92, 1.0)
}
