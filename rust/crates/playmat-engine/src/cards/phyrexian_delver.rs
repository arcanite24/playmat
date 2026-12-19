//! Phyrexian Delver: "When Phyrexian Delver enters the battlefield, return target creature card from your graveyard
//! to the battlefield. You lose life equal to that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhyrexianDelver.PhyrexianDelverEffect", apply)];

/// Returns the target creature card from the graveyard to the battlefield under your control, then you lose life equal
/// to that card's mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    let mv = game.obj(card).def.mana_value() as i32;
    if game.obj(card).zone == Zone::Graveyard {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    lose_life(game, you, mv);
    Some(())
}
