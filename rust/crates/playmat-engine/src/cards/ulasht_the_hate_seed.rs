//! Ulasht, the Hate Seed: "Ulasht, the Hate Seed enters with a +1/+1 counter on it for each other red creature you
//! control and a +1/+1 counter on it for each other green creature you control."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("UlashtTheHateSeed.UlashtTheHateSeedEffect", apply)];

/// Counts other red creatures and other green creatures the controller controls, then enters with that many +1/+1
/// counters. A creature that is both red and green counts twice.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    let you = cx.controller();
    let mut amount = 0;
    for &p in game.battlefield.iter() {
        if p == id || game.obj(p).phased_out || game.obj(p).controller != you {
            continue;
        }
        if !game.has_type(p, CardType::Creature) {
            continue;
        }
        let cols = game.colors(p);
        if cols.contains(&Color::R) {
            amount += 1;
        }
        if cols.contains(&Color::G) {
            amount += 1;
        }
    }
    if amount > 0 {
        add_entering_counters_by(game, id, "+1/+1", amount, Some(you));
    }
    Some(())
}
