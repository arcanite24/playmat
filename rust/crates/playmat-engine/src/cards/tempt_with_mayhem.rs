//! Tempt with Mayhem: "Tempting offer - Choose target instant or sorcery spell. Each opponent may copy that spell and
//! may choose new targets for the copy they control. You copy that spell once plus an additional time for each
//! opponent who copied the spell this way. You may choose new targets for the copies you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TemptWithMayhem.TemptWithMayhemEffect", apply)];

/// Offers each opponent a copy of the targeted instant or sorcery spell, then creates one copy plus one per opponent
/// who accepted for the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell_id) = cx.obj(0) else { return Some(()) };
    let Some(original) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none())
        .cloned()
    else {
        return Some(());
    };
    let you = cx.controller();
    let spell_name = log::object(game, spell_id);
    let mut count = 0usize;
    for opp in game.opponents_of(you) {
        let message = format!("Copy {spell_name}?");
        if choose_use(game, d, opp, &message)? {
            copy_spell_with(game, d, &original, opp, true, false)?;
            count += 1;
        }
    }
    for _ in 0..(count + 1) {
        copy_spell_with(game, d, &original, you, true, false)?;
    }
    Some(())
}
