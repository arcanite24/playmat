//! Diabolic Servitude: "When Diabolic Servitude enters, return target creature card from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("DiabolicServitude.DiabolicServitudeReturnCreatureEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let controller = cx.controller();
    enter_battlefield(game, d, card, controller, false);
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        game.obj_mut(cx.source_id()).chosen = Some((card, zcc));
    }
    Some(())
}
