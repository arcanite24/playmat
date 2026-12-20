//! Idol of False Gods: "{1}{C}, {T}: Create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this
//! creature: Add {C}.\" Whenever another Eldrazi you control dies, put a +1/+1 counter on Idol of False Gods. As long
//! as Idol of False Gods has eight or more +1/+1 counters on it, it's a 0/0 creature in addition to its other types
//! and it has annihilator 2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "IdolOfFalseGods.IdolOfFalseGodsEffect",
    is_active_source,
    Layer::CardType(add_creature),
)
.abilities(&["new AnnihilatorAbility(2)"])
.and_layers(&[Layer::Ability(annihilator), Layer::SetPt(set_0_0)])];

/// Matches Idol of False Gods while it is on the battlefield with eight or more +1/+1 counters.
fn is_active_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield && game.obj(id).counter("+1/+1") >= 8
}

/// Adds the Creature card type (layer 4).
fn add_creature(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

/// Grants annihilator 2 (layer 6).
fn annihilator(_game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    cx.abilities.to_vec()
}

/// Sets base power and toughness to 0/0 (layer 7b).
fn set_0_0(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (0, 0)
}
