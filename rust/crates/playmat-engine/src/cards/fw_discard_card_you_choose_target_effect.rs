//! `DiscardCardYouChooseTargetEffect(int numberCardsToDiscard, FilterCard filter)` (Gruesome Discovery):
//! target player reveals their hand, you choose `n` matching cards from it, and that player discards them.
//! The 0-arg and 1-arg overloads are handled natively by `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DiscardCardYouChooseTargetEffect", apply).args(&["int", "filter"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let Some(n) = cx.arg_int(0).filter(|&k| k > 0).map(|k| k as usize) else { return Some(()) };
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = hand.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: true, cards });
    }
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|c| game.filter_matches(filter, you, Some(cx.source_id()), *c))
        .collect();
    let count = n.min(possible.len());
    if count == 0 {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &possible, count, count, &rule)?;
    let mut any = false;
    for c in chosen {
        if game.obj(c).zone == Zone::Hand {
            discard_card(game, target_player, c);
            any = true;
        }
    }
    if any {
        game.discarded_cards();
    }
    Some(())
}
