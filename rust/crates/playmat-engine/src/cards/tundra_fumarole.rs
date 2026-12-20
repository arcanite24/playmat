//! Tundra Fumarole: "Tundra Fumarole deals 4 damage to target creature or planeswalker. Add {C} for each {S} spent
//! to cast this spell. Until end of turn, you don't lose this mana as steps and phases end."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TundraFumarole.TundraFumaroleEffect", apply)];

/// Adds {C} for each {S} spent to cast this spell; it stays in the pool until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let snow = game.obj(cx.source_id()).snow_spent;
    if snow > 0 {
        let p = game.player_mut(cx.controller());
        p.mana_pool.colorless += snow;
        p.eot_mana.colorless += snow;
    }
    Some(())
}
