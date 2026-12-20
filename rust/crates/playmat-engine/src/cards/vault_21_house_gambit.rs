//! Vault 21: House Gambit: "III -- Reveal up to five nonland cards from your hand. For each of those cards that
//! has the same mana value as another card revealed this way, create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Vault21HouseGambit.Vault21HouseGambitEffect", apply).tokens(&["TreasureToken"])];

/// Lets the controller reveal up to five nonland cards from hand and creates a Treasure token for each revealed
/// card whose mana value appears at least twice among the revealed cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = hand.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &possible, 0, 5, &rule)?;
    if chosen.is_empty() {
        return Some(());
    }
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    let shown = chosen.iter().map(|&c| (c, Zone::Hand)).collect();
    game.revealed.push(crate::state::Revealed { source: src, zcc: src_zcc, paren: false, cards: shown });
    let mut counts: std::collections::HashMap<u32, i32> = std::collections::HashMap::new();
    for c in chosen {
        let mv = game.obj(c).def.mana_value();
        *counts.entry(mv).or_insert(0) += 1;
    }
    let total: i32 = counts.values().copied().filter(|&n| n > 1).sum();
    if total > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], total);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
