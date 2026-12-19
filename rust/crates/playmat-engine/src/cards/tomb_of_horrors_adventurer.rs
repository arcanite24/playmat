//! Tomb of Horrors Adventurer: "When Tomb of Horrors Adventurer enters, you take the initiative. Whenever you cast
//! your second spell each turn, copy it. If you've completed a dungeon, copy that spell twice instead. You may choose
//! new targets for the copies."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TombOfHorrorsAdventurer.TombOfHorrorsAdventurerEffect", apply)];

/// Copies the second spell cast this turn once, or twice if the controller has completed a dungeon, allowing new
/// targets for the copies.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let copies = if !game.player(you).completed_dungeons.is_empty() { 2 } else { 1 };
    for _ in 0..copies {
        copy_spell_with(game, d, &original, you, true, false)?;
    }
    Some(())
}
