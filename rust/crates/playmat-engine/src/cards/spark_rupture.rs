//! Spark Rupture: "When Spark Rupture enters the battlefield, draw a card. Each planeswalker with one or more
//! loyalty counters on it loses all abilities and is a creature with power and toughness each equal to the number of
//! loyalty counters on it."

use super::*;
use crate::card::CardType;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SparkRupture.SparkRuptureEffect",
    planeswalker_with_loyalty,
    Layer::SetCardTypes(creature_only),
)
.and_layers(&[Layer::LoseAllAbilities, Layer::SetPt(loyalty_pt)])];

/// Matches planeswalkers on the battlefield with at least one loyalty counter.
/// Uses `o.is(CardType::Planeswalker)` rather than `game.has_type` so Layer 6 (`LoseAllAbilities`) and
/// Layer 7b (`SetPt`) still affect the same permanents after Layer 4 replaces their card types with Creature.
fn planeswalker_with_loyalty(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.counter("loyalty") > 0 && o.is(CardType::Planeswalker)
}

fn creature_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Creature])
}

fn loyalty_pt(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let n = game.obj(id).counter("loyalty");
    (n, n)
}
