//! Transcendent Dragon: "Flash. Flying. When this creature enters, if you cast it, counter target spell. If that spell
//! is countered this way, exile it instead of putting it into its owner's graveyard, then you may cast it without
//! paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TranscendentDragon.TranscendentDragonEffect", apply)];

/// Counters the targeted spell into exile; if countered this way and still in exile, lets the controller cast it
/// without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack || cant_be_countered(game, spell) {
        return Some(());
    }
    note_countered(game, spell, cx.source_id(), you);
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
    game.move_to(spell, Zone::Exile);
    if game.obj(spell).zone == Zone::Exile {
        super::breaching_dragonstorm::cast_for_free(game, d, you, spell, |_, _| true)?;
    }
    Some(())
}
