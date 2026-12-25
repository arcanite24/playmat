//! Cyclonus, the Saboteur // Cyclonus, Cybertronian Fighter: "Whenever Cyclonus deals combat damage to a player,
//! convert it. If you do, there is an additional beginning phase after this phase."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CyclonusTheSaboteur.CyclonusCybertronianFighterEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let was_name = game.obj(src).def.name.clone();
    cx.run(game, d, &[EffectDef::TransformSourceEffect]);
    let now_name = game.obj(src).def.name.clone();
    if was_name != now_name {
        if let Some(active) = game.active {
            game.extra_phases.push((active, Step::Untap, None, false));
        }
    }
    Some(())
}
