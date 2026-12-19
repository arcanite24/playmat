//! Burn the Impure: "Burn the Impure deals 3 damage to target creature. If that creature has infect, Burn the Impure
//! deals 3 damage to that creature's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BurnTheImpure.BurnTheImpureEffect", apply)];

/// Deals 3 damage to the target creature, and if it has infect, 3 damage to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let has_infect = game.has_ability(perm, &AbilityDef::InfectAbility);
    let perm_controller = game.obj(perm).controller;
    deal_damage(game, cx.source_id(), Target::Obj(perm), 3, false);
    if has_infect {
        deal_damage(game, cx.source_id(), Target::Player(perm_controller), 3, false);
    }
    Some(())
}
