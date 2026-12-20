//! `GainProtectionFromTypeTargetEffect(Duration.EndOfTurn, filter)`: target permanent gains protection from
//! `filter` until end of turn (Tel-Jilad Defiance, Tower of the Magistrate).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GainProtectionFromTypeTargetEffect", apply)
    .args(&["one_of:Duration.EndOfTurn", "filter"])];

/// Grants protection from the translated `FilterCard` until end of turn to each targeted permanent still on
/// the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let filter = cx.filters.first()?.clone();
    let ability = AbilityDef::ProtectionAbility { filter, permanent_only: false };
    for target in cx.objs(0) {
        if game.obj(target).zone == Zone::Battlefield {
            grant(game, target, &ability);
        }
    }
    Some(())
}
