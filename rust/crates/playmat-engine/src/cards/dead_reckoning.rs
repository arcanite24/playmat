//! Dead Reckoning: "You may put target creature card from your graveyard on top of your library. If you do, Dead
//! Reckoning deals damage equal to that card's power to target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeadReckoning.DeadReckoningEffect", apply)];

/// optionally moves the graveyard creature card to top of library, then deals damage equal to its power
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let message = format!("Put {} on top of your library?", game.obj(card).name());
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    let power = game.power_toughness(card).0;
    to_library(game, card, true);
    if power < 1 {
        return Some(());
    }
    if let Some(target_creature) = cx.obj(1) {
        if game.obj(target_creature).zone == Zone::Battlefield {
            deal_damage(game, cx.source_id(), Target::Obj(target_creature), power, false);
        }
    }
    Some(())
}
