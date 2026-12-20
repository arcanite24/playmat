//! Weight of Spires: "Weight of Spires deals damage to target creature equal to the number of nonbasic lands that
//! creature's controller controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WeightOfSpires.WeightOfSpiresEffect", apply)];

/// Deals damage to target creature equal to the number of nonbasic lands its controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(creature).controller;
    let dmg = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == ctrl && game.has_type(o, CardType::Land) && !game.has_supertype(o, "BASIC"))
        .count() as i32;
    if dmg > 0 {
        deal_damage(game, cx.source_id(), Target::Obj(creature), dmg, false);
    }
    Some(())
}
