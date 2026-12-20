//! Noetic Scales: "At the beginning of each player's upkeep, return to its owner's hand each creature that player
//! controls with power greater than the number of cards in their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NoeticScales.NoeticScalesEffect", apply)];

/// Returns to its owner's hand every creature the active player controls whose power exceeds their hand size.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let hand_size = game.player(player).hand.len() as i32;
    let to_bounce: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == player
                && game.has_type(id, CardType::Creature)
                && game.power_toughness(id).0 > hand_size
        })
        .collect();
    for id in to_bounce {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Hand);
        }
    }
    Some(())
}
