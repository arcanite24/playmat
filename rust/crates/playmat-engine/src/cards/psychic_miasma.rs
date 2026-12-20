//! Psychic Miasma: "Target player discards a card. If a land card is discarded this way, return Psychic Miasma to its
//! owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PsychicMiasma.PsychicMiasmaEffect", apply)];

/// Target player discards a card; if it is a land card, returns this spell to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let discarded = discard(game, d, player, 1);
    if d.stopped() {
        return None;
    }
    if discarded.iter().any(|&c| game.has_type(c, CardType::Land)) {
        let src = cx.source_id();
        if game.obj(src).zone == Zone::Stack {
            game.move_to(src, Zone::Hand);
        }
    }
    Some(())
}
