//! Judith, Carnage Connoisseur: "Whenever you cast an instant or sorcery spell, choose one --
//! * That spell gains deathtouch and lifelink.
//! * Create a 2/2 red Imp creature token with 'When this creature dies, it deals 2 damage to each opponent.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JudithCarnageConnoisseur.JudithCarnageConnoisseurEffect", apply)];

/// Grants deathtouch and lifelink to the targeted spell while it remains on the stack.
/// Stashes the original `CardDef` in `until_end_of_turn_def` so `Game::move_to` restores it when the spell leaves
/// the stack (and cleanup restores it at end of turn).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let on_stack = game.obj(spell).zone == Zone::Stack
        && game.stack.iter().any(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
    if !on_stack {
        return Some(());
    }
    let ob = game.obj_mut(spell);
    let old = ob.def.clone();
    let mut def = (*old).clone();
    if !def.abilities.contains(&AbilityDef::DeathtouchAbility) {
        def.abilities.push(AbilityDef::DeathtouchAbility);
    }
    if !def.abilities.contains(&AbilityDef::LifelinkAbility) {
        def.abilities.push(AbilityDef::LifelinkAbility);
    }
    ob.def = Arc::new(def);
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old);
    }
    Some(())
}
