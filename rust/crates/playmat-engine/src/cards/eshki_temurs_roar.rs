//! Eshki, Temur's Roar: "Whenever you cast a creature spell, put a +1/+1 counter on Eshki. If that spell's power
//! is 4 or greater, draw a card. If that spell's power is 6 or greater, Eshki deals damage equal to Eshki's power
//! to each opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("EshkiTemursRoar.EshkiTemursRoarCondition.FOUR", spell_power_4),
    Handler::condition("EshkiTemursRoar.EshkiTemursRoarCondition.SIX", spell_power_6),
];

fn spell_power_at_least(game: &Game, _source: ObjId, min_power: i32) -> bool {
    let Some(item) = game.stack.last() else { return false };
    let spell = item
        .targets
        .first()
        .and_then(|g| g.first())
        .and_then(|t| if let Target::Obj(o) = t { Some(*o) } else { None })
        .or_else(|| game.watch.spells.last().map(|s| s.card));
    let Some(id) = spell else { return false };
    let o = game.obj(id);
    let p = if o.zone == Zone::Stack {
        game.power_toughness(id).0
    } else {
        o.power_lki.unwrap_or(o.def.power)
    };
    p >= min_power
}

fn spell_power_4(game: &Game, _you: Seat, source: ObjId) -> bool {
    spell_power_at_least(game, source, 4)
}

fn spell_power_6(game: &Game, _you: Seat, source: ObjId) -> bool {
    spell_power_at_least(game, source, 6)
}
