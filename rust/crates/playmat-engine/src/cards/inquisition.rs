//! Inquisition: "Target player reveals their hand. Inquisition deals damage to that player equal to the number of
//! white cards in their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Inquisition.InquisitionEffect", apply)];

/// Reveals the target player's hand and deals damage to them equal to the number of white cards in it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let cards: Vec<(ObjId, Zone)> = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    let white_count = hand.iter().filter(|&&c| game.colors(c).contains(&Color::W)).count() as i32;
    if white_count > 0 {
        deal_damage(game, cx.source_id(), Target::Player(target_player), white_count, false);
    }
    Some(())
}
