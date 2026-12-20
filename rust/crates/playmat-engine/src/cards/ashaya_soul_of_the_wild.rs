//! Ashaya, Soul of the Wild: "Ashaya, Soul of the Wild's power and toughness are each equal to the number of lands you
//! control. Nontoken creatures you control are Forest lands in addition to their other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AshayaSoulOfTheWild.AshayaSoulOfTheWildEffect",
    affects,
    Layer::CardType(add_land_type),
)
.and_layers(&[Layer::Type(add_forest_subtype), Layer::Ability(add_green_mana)])];

/// Nontoken creatures controlled by Ashaya's controller on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == cx.controller && !o.token && game.has_type(id, CardType::Creature)
}

/// Adds the Land card type in Layer 4.
fn add_land_type(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Land]
}

/// Adds the Forest subtype in Layer 4.
fn add_forest_subtype(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Forest".into()]
}

/// Grants `{T}: Add {G}` (inherent to Forest), unless the permanent already has a printed green mana ability.
fn add_green_mana(game: &Game, _: &StaticCx, id: ObjId) -> Vec<AbilityDef> {
    if game.obj(id).def.abilities.iter().any(|a| matches!(a, AbilityDef::GreenManaAbility { .. })) {
        Vec::new()
    } else {
        vec![AbilityDef::GreenManaAbility { effects: Vec::new(), cost: Vec::new() }]
    }
}
