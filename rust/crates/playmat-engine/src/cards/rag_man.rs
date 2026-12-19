//! Rag Man: "{B}{B}{B}, {T}: Target opponent reveals their hand and discards a creature card at random. Activate only
//! during your turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RagMan.RagManDiscardEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> =
        game.player(player).hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if !creatures.is_empty() {
        let i = if creatures.len() > 1 { game.rng.next_int_bound(creatures.len() as i32) as usize } else { 0 };
        discard_card(game, player, creatures[i]);
        game.discarded_cards();
    }
    Some(())
}
