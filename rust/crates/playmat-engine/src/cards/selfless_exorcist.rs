//! Selfless Exorcist: "{T}: Exile target creature card from a graveyard. That card deals damage equal to its power to
//! Selfless Exorcist."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SelflessExorcist.SelflessExorcistEffect", apply)];

/// Exiles the targeted creature card from a graveyard, then that card deals damage equal to its power to Selfless
/// Exorcist if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let power = game.power_toughness(card).0;
    if power > 0 {
        deal_damage(game, card, Target::Obj(cx.source_id()), power, false);
    }
    Some(())
}
