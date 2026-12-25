//! Asmoranomardicadaistinaculdacar: "Sacrifice two Foods: Target creature deals 6 damage to itself."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Asmoranomardicadaistinaculdacar.AsmoranomardicadaistinaculdacarEffect", apply)];

/// Target creature deals 6 damage to itself (damage source is the creature itself).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else { return Some(()) };
    if game.obj(p).zone != Zone::Battlefield || game.obj(p).phased_out {
        return Some(());
    }
    deal_damage(game, p, Target::Obj(p), 6, false);
    Some(())
}
