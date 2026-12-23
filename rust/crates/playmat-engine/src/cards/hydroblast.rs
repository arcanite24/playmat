//! Hydroblast: "Choose one: Counter target spell if it's red; or destroy target permanent if it's red."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Hydroblast.HydroblastCounterEffect", apply),
    Handler::effect("Hydroblast.HydroblastDestroyEffect", destroy_red),
];

/// Counters the targeted spell if it is red.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone == Zone::Stack
        && game.colors(spell).contains(&crate::card::Color::R)
        && !cant_be_countered(game, spell)
    {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}

/// Destroys the targeted permanent if it is red.
fn destroy_red(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone == Zone::Battlefield && game.colors(perm).contains(&Color::R) {
        destroy(game, perm);
    }
    Some(())
}
