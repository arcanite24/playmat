//! Eater of the Dead: "{0}: If Eater of the Dead is tapped, exile target creature card from a graveyard and untap
//! Eater of the Dead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EaterOfTheDead.EaterOfTheDeadEffect", apply)];

/// If the source is tapped on the battlefield, exiles the target creature card from a graveyard and untaps it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let me = cx.source_id();
    if !cx.source_on_battlefield(game) || !game.obj(me).tapped {
        return Some(());
    }
    if let Some(card) = cx.obj(0) {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
        }
    }
    untap_permanent(game, me);
    Some(())
}
