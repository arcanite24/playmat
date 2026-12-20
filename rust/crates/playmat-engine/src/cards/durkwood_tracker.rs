//! Durkwood Tracker: "{1}{G}, {T}: If Durkwood Tracker is on the battlefield, it deals damage equal to its power to
//! target attacking creature. That creature deals damage equal to its power to Durkwood Tracker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DurkwoodTracker.DurkwoodTrackerEffect", apply)];

/// If the source is still the same permanent on the battlefield, it and the target attacking creature deal damage
/// equal to their powers to each other.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let me = cx.source_id();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let my_power = game.power_toughness(me).0;
    deal_damage(game, me, Target::Obj(target), my_power, false);
    let target_power = game.power_toughness(target).0;
    deal_damage(game, target, Target::Obj(me), target_power, false);
    Some(())
}
