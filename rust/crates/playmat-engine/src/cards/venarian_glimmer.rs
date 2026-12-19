//! Venarian Glimmer: "Target player reveals their hand. You choose a nonland card with mana value X or less from it.
//! That player discards that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VenarianGlimmer.VenarianGlimmerEffect", apply)];

/// Reveals the target player's hand, lets the controller choose a nonland card with mana value X or less from it, and
/// forces that player to discard the chosen card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let x = cx.item.x.max(0);
    let hand = game.player(target_player).hand.clone();
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| !game.has_type(c, CardType::Land) && game.obj(c).def.mana_value() as i32 <= x)
        .collect();
    if !hand.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: true, cards });
    }
    if !possible.is_empty() {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, you, &hand, &possible, 1, 1, &rule)?;
        if !chosen.is_empty() {
            for c in chosen {
                discard_card(game, target_player, c);
            }
            game.discarded_cards();
        }
    }
    Some(())
}
