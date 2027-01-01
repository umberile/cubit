//! White stone and gold in a soft light from the centre of the city.

use super::{spirv, Look};

pub fn look() -> Look {
    Look {
        surface: spirv!("basilica_surface.frag"),
        air: spirv!("basilica_air.frag"),
        shafts: None,
        glass: None,
        hand: None,
        gilded: false,
        sun: None,
        shapes: |_, _| {},
    }
}
