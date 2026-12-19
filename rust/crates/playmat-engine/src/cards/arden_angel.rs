//! Arden Angel: "Flying. At the beginning of your upkeep, if Arden Angel is in your graveyard, roll a four-sided die.
//! If the result is 1, return Arden Angel from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArdenAngel.ArdenAngelEffect", apply)];

/// Rolls a d4; on a 1, returns this card from the graveyard to the battlefield under its controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    if roll_die(game, you, 4, src) != 1 {
        return Some(());
    }
    if game.obj(src).zone == Zone::Graveyard && game.obj(src).zcc == zcc {
        enter_battlefield(game, d, src, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
