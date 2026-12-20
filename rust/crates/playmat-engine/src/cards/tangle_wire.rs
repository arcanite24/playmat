//! Tangle Wire: "At the beginning of each player's upkeep, that player taps an untapped artifact, creature, or land
//! they control for each fade counter on this artifact."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TangleWire.TangleWireEffect", apply)];

/// The upkeep player chooses and taps an untapped artifact, creature, or land they control for each fade counter on
/// Tangle Wire (up to the number of eligible permanents they control).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    if game.player(player).lost {
        return Some(());
    }
    let counter_count = game.obj(cx.source_id()).counter("fade").max(0) as usize;
    if counter_count == 0 {
        return Some(());
    }
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == player
                && !game.obj(id).tapped
                && (game.has_type(id, CardType::Artifact)
                    || game.has_type(id, CardType::Creature)
                    || game.has_type(id, CardType::Land))
        })
        .collect();
    let amount = counter_count.min(candidates.len());
    if amount == 0 {
        return Some(());
    }
    let chosen = choose_cards(game, d, player, &candidates, &candidates, amount, amount, "")?;
    for perm in chosen {
        if game.obj(perm).zone == Zone::Battlefield {
            tap(game, perm);
        }
    }
    Some(())
}
