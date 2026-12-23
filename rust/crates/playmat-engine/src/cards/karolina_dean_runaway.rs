//! Karolina Dean, Runaway: "At the beginning of your first main phase, add {W}{U}{B}{R}{G}. This mana can't be spent
//! to cast spells from your hand."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("KarolinaDeanRunaway.KarolinaDeanRunawayManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    if !cx.spell() {
        return true;
    }
    let o = game.obj(cx.on);
    if o.owner != cx.seat {
        return true;
    }
    if o.zone == Zone::Stack {
        o.cast_from != Some(Zone::Hand)
    } else {
        o.zone != Zone::Hand
    }
}
