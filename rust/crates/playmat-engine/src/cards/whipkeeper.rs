//! Whipkeeper: "{T}: Whipkeeper deals damage to target creature equal to the damage already dealt to it this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Whipkeeper.WhipkeeperEffect", apply)];

/// Deals damage to the target creature equal to the damage currently marked on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let damage = game.obj(creature).damage;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Obj(creature), damage, false);
    }
    Some(())
}
