//! Desertion: "Counter target spell. If an artifact or creature spell is countered this way, put that card onto the
//! battlefield under your control instead of into its owner's graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Desertion.DesertionEffect", apply)];

/// Counters target spell. If it is an artifact or creature spell, puts it onto the battlefield under the controller's
/// control instead of into its owner's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack || cant_be_countered(game, spell) {
        return Some(());
    }
    let steal = game.has_type(spell, CardType::Artifact) || game.has_type(spell, CardType::Creature);
    note_countered(game, spell, cx.source_id(), cx.controller());
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
    if steal {
        enter_battlefield(game, d, spell, cx.controller(), false);
        if d.stopped() {
            return None;
        }
    } else {
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
