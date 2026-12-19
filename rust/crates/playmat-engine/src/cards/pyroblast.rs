//! Pyroblast: "Choose one: Counter target spell if it's blue; or destroy target permanent if it's blue."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Pyroblast.PyroblastCounterTargetEffect", counter_blue),
    Handler::effect("Pyroblast.PyroblastDestroyTargetEffect", destroy_blue),
];

fn counter_blue(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone == Zone::Stack
        && game.colors(spell).contains(&Color::U)
        && !cant_be_countered(game, spell)
    {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}

fn destroy_blue(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone == Zone::Battlefield && game.colors(perm).contains(&Color::U) {
        destroy(game, perm);
    }
    Some(())
}
