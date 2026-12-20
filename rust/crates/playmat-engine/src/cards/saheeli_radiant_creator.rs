//! Saheeli, Radiant Creator: "Whenever you cast an Artificer or artifact spell, you get {E}. At the beginning of
//! combat on your turn, you may pay {E}{E}{E}. When you do, create a token that's a copy of target permanent you
//! control, except it's a 5/5 artifact creature in addition to its other types and has haste. Sacrifice it at the
//! beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SaheeliRadiantCreator.SaheeliRadiantCreatorCopyEffect", apply)];

/// Creates a token copy of the targeted permanent as a 5/5 artifact creature with haste in addition to its other
/// types, and schedules its sacrifice at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(of) = cx.obj(0) else { return Some(()) };
    if game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let mods = |def: &mut CardDef| {
        if !def.types.contains(&CardType::Artifact) {
            def.types.push(CardType::Artifact);
        }
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        if !def.abilities.contains(&AbilityDef::HasteAbility) {
            def.abilities.push(AbilityDef::HasteAbility);
        }
        def.remove_pt_cda();
        def.power = 5;
        def.toughness = 5;
    };
    let made = token_copy_modified(game, d, of, you, 1, &mods);
    if d.stopped() {
        return None;
    }
    remove_tokens_at_next_end_step(game, &made, cx.source_id(), you, false);
    Some(())
}
