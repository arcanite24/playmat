//! Urborg: "{T}: Add {B}. {T}: Target creature loses first strike or swampwalk until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Urborg.UrborgEffect", apply)];

/// Asks whether target creature loses first strike or swampwalk, then removes the chosen ability until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let first_strike = choose_use(game, d, you, "Which ability should be lost? First Strike or Swampwalk?")?;
    let ability = if first_strike {
        AbilityDef::FirstStrikeAbility
    } else {
        AbilityDef::SwampwalkAbility
    };
    let eff = EffectDef::LoseAbilityTargetEffect { ability: Box::new(ability), until_your_next_turn: false };
    cx.run(game, d, &[eff]);
    Some(())
}
