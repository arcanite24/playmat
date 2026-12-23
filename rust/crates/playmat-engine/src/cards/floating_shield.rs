//! Floating Shield: "Sacrifice Floating Shield: Target creature gains protection from the chosen
//! color until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FloatingShield.FloatingShieldEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(color) = super::hall_of_triumph::chosen_color(game, cx.source_id()) else {
        return Some(());
    };
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target,
        zcc,
        ability: AbilityDef::ProtectionFromColorAbility { c: color },
        until_end_of_turn: true,
        until_turn_of: None,
    });
    Some(())
}
