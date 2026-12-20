//! Blinding Beam: "Choose one -
//! - Tap two target creatures;
//! - or creatures don't untap during target player's next untap step."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlindingBeam.BlindingBeamEffect", apply)];

/// Registers a one-shot untap lock preventing the target player's creatures from untapping during their next untap
/// step (matching XMage's BlindingBeamEffect2, which checks permanent.isControlledBy(targetPlayerId)).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let turn = game.turn;
    game.dont_untap_next.push((
        target_player,
        "you".into(),
        Filter::of(vec![Pred::Type { t: CardType::Creature }]),
        cx.source_id(),
        turn,
    ));
    Some(())
}
