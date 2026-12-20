//! Last Rites: "Discard any number of cards. Target player reveals their hand, then you choose a nonland card from
//! it for each card discarded this way. That player discards those cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LastRites.LastRitesEffect", apply)];

/// Controller discards any number of cards, then target player reveals their hand and controller chooses that many
/// nonland cards from it for that player to discard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else { return Some(()) };
    let rule = item_rule(game, cx.item);
    let my_hand = game.player(you).hand.clone();
    let mut discard_count = 0usize;
    if !my_hand.is_empty() {
        let chosen = choose_cards(game, d, you, &my_hand, &my_hand, 0, usize::MAX, &rule)?;
        if !chosen.is_empty() {
            for c in chosen {
                if game.obj(c).zone == Zone::Hand {
                    discard_card(game, you, c);
                    discard_count += 1;
                }
            }
            game.discarded_cards();
        }
    }
    let target_hand = game.player(target).hand.clone();
    if !target_hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = target_hand.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: true, cards });
    }
    if discard_count == 0 {
        return Some(());
    }
    let possible: Vec<ObjId> =
        target_hand.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
    if !possible.is_empty() {
        let n = discard_count.min(possible.len());
        let chosen = choose_cards(game, d, you, &target_hand, &possible, n, n, &rule)?;
        for c in chosen {
            discard_card(game, target, c);
        }
        game.discarded_cards();
    }
    Some(())
}
