//! Maskwood Nexus: "Creatures you control are every creature type. The same is true for creature spells you control
//! and creature cards you own that aren't on the battlefield. {3}, {T}: Create a 2/2 blue Shapeshifter creature token
//! with changeling."

use super::gain_all_creature_types_attached_effect::CREATURE_TYPES;
use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "MaskwoodNexus.MaskwoodNexusEffect",
    affects,
    Layer::Type(all_creature_types),
)
.in_any_zone()];

/// Matches creatures you control, creature spells you control, and creature cards you own in other zones.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    match o.zone {
        Zone::Battlefield | Zone::Stack => o.controller == cx.controller && game.has_type(id, CardType::Creature),
        _ => o.owner == cx.controller && o.def.is(CardType::Creature),
    }
}

/// Every creature subtype (`isAllCreatureTypes`).
fn all_creature_types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    CREATURE_TYPES.iter().map(|s| s.to_string()).collect()
}
