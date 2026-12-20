//! Urdnan, Dromoka Warrior: "Whenever you attack, target attacking creature with a +1/+1 counter on it gains first
//! strike until end of turn. If that creature has two or more +1/+1 counters on it, it gains double strike until end
//! of turn instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UrdnanDromokaWarrior.UrdnanDromokaWarriorEffect", apply)];

/// Grants double strike until end of turn if the targeted creature has two or more +1/+1 counters, otherwise first
/// strike until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(perm).counter("+1/+1") >= 2 {
        grant(game, perm, &AbilityDef::DoubleStrikeAbility);
    } else {
        grant(game, perm, &AbilityDef::FirstStrikeAbility);
    }
    Some(())
}
