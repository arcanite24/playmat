//! Jaded Response: "Counter target spell if it shares a color with a creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JadedResponse.JadedResponseEffect", apply)];

/// Counters the targeted spell if any creature you control shares at least one color with it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let spell_colors = game.colors(spell);
    if spell_colors.is_empty() {
        return Some(());
    }
    let shares = game.battlefield.iter().copied().any(|p| {
        game.obj(p).controller == you
            && game.has_type(p, CardType::Creature)
            && game.colors(p).iter().any(|c| spell_colors.contains(c))
    });
    if shares && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), you);
        Arc::make_mut(&mut game.stack)
            .retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
