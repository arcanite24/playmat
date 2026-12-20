//! Shiko and Narset, Unified: "Flurry - Whenever you cast your second spell each turn, copy that spell if it targets a
//! permanent or player, and you may choose new targets for the copy. If you don't copy a spell this way, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShikoAndNarsetUnified.ShikoAndNarsetEffect", apply)];

/// Copies the controller's second spell cast this turn if it targets a permanent or player (asking whether to choose
/// new targets); otherwise draws a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell_card) = game.watch.spells.iter().filter(|s| s.caster == you).nth(1).map(|s| s.card) else {
        return Some(());
    };
    let Some(original) = game.stack.iter().find(|i| i.card == spell_card).cloned() else {
        return Some(());
    };
    let targets_perm_or_player = original.targets.iter().flatten().any(|t| match t {
        Target::Player(p) => !game.player(*p).lost,
        Target::Obj(o) => game.obj(*o).zone == Zone::Battlefield,
    });
    if targets_perm_or_player {
        let msg = format!("Choose new targets for the copy of {}?", log::object(game, original.card));
        let new_targets = choose_use(game, d, you, &msg)?;
        copy_spell_with(game, d, &original, you, new_targets, false)?;
    } else {
        draw(game, you, 1);
    }
    Some(())
}
