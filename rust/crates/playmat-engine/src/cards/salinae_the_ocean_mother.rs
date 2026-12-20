//! Salinae, the Ocean Mother: "This spell costs {X} less to cast, where X is your devotion to blue. Trample.
//! Whenever you cast an artifact or creature spell, copy it, except the copy is a 1/1 Fish creature in addition to its
//! other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SalinaeTheOceanMother.SalinaeTheOceanMotherEffect", apply)];

/// Copies the triggering spell on the stack and modifies the copy to be a 1/1 Fish creature in addition to its other
/// types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let copy = copy_spell_with(game, d, &original, cx.controller(), false, false)?;
    let def = Arc::make_mut(&mut game.obj_mut(copy).def);
    if !def.types.contains(&CardType::Creature) {
        def.types.push(CardType::Creature);
    }
    if !def.subtypes.iter().any(|s| s == "Fish") {
        def.subtypes.push("Fish".into());
    }
    def.remove_pt_cda();
    def.power = 1;
    def.toughness = 1;
    Some(())
}
