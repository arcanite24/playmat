//! Planar Nexus: "Planar Nexus is every nonbasic land type."

use super::*;

const NONBASIC_LAND_TYPES: &[&str] = &[
    "Cave",
    "Desert",
    "Dimension",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Reef",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "PlanarNexus.PlanarNexusEffect",
    is_source,
    Layer::Type(all_nonbasic_land_types),
)
.in_any_zone()];

fn is_source(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// Adds every nonbasic land subtype (`SubTypeSet.NonBasicLandType`) in Layer 4.
fn all_nonbasic_land_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    NONBASIC_LAND_TYPES.iter().map(|s| (*s).to_string()).collect()
}
