//! Donal, Herald of Wings: "Whenever you cast a nonlegendary creature spell with flying, you may copy it, except the
//! copy is a 1/1 Spirit in addition to its other types. Do this only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DonalHeraldOfWings.DonalHeraldOfWingsEffect", apply)];

/// Copies the triggering spell on the stack (without asking for new targets); the copy is a 1/1 Spirit in addition to
/// its other types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let copy = copy_spell_with(game, d, &original, you, false, false)?;
    let def = Arc::make_mut(&mut game.obj_mut(copy).def);
    if !def.subtypes.iter().any(|s| s == "Spirit") {
        def.subtypes.push("Spirit".into());
    }
    def.power = 1;
    def.toughness = 1;
    Some(())
}
