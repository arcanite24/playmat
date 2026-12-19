//! Carbonize: "Carbonize deals 3 damage to any target. If it's a creature, it can't be regenerated this turn, and if
//! it would die this turn, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Carbonize.CarbonizeEffect", apply)];

/// If the target is a creature on the battlefield, prevents regeneration this turn and replaces dying with exile this
/// turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(p).zone != Zone::Battlefield || !game.has_type(p, CardType::Creature) {
        return Some(());
    }
    let zcc = game.obj(p).zcc;
    game.eot_effects.push((
        EffectDef::CantRegenerateTargetEffect { target: Some((p, zcc)) },
        cx.controller(),
        cx.source_id(),
    ));
    game.obj_mut(p).exile_instead_of_dying = true;
    Some(())
}
