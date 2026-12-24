//! Omo, Queen of Vesuva:
//! "Each land with an everything counter on it is every land type in addition to its other types.
//! Each nonland creature with an everything counter on it is every creature type."

use super::gain_all_creature_types_attached_effect::CREATURE_TYPES;
use super::*;
use crate::card::AbilityDef;

const ALL_LAND_TYPES: &[&str] = &[
    "Plains",
    "Island",
    "Swamp",
    "Mountain",
    "Forest",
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

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("OmoQueenOfVesuva.OmoQueenOfVesuvaLandEffect", is_everything_land, Layer::Type(all_land_types))
        .and_layers(&[Layer::Ability(basic_mana_abilities)]),
    Handler::continuous(
        "OmoQueenOfVesuva.OmoQueenOfVesuvaCreatureEffect",
        is_everything_nonland_creature,
        Layer::Type(all_creature_types),
    ),
];

fn is_everything_land(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && !o.phased_out && o.counter("everything") > 0 && game.has_type(id, CardType::Land)
}

fn is_everything_nonland_creature(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && !o.phased_out
        && o.counter("everything") > 0
        && game.has_type(id, CardType::Creature)
        && !game.has_type(id, CardType::Land)
}

fn all_land_types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    ALL_LAND_TYPES.iter().map(|s| (*s).to_string()).collect()
}

fn basic_mana_abilities(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![
        AbilityDef::WhiteManaAbility { effects: Vec::new(), cost: Vec::new() },
        AbilityDef::BlueManaAbility { effects: Vec::new(), cost: Vec::new() },
        AbilityDef::BlackManaAbility { effects: Vec::new(), cost: Vec::new() },
        AbilityDef::RedManaAbility { effects: Vec::new(), cost: Vec::new() },
        AbilityDef::GreenManaAbility { effects: Vec::new(), cost: Vec::new() },
    ]
}

fn all_creature_types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    CREATURE_TYPES.iter().map(|s| (*s).to_string()).collect()
}
