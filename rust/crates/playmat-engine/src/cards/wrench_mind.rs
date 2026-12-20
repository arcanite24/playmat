//! Wrench Mind: "Target player discards two cards unless they discard an artifact card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WrenchMind.WrenchMindEffect", apply).filters(&["StaticFilters.FILTER_CARD_ARTIFACT"]),
];

/// If target player has an artifact card and chooses to discard one, they discard that artifact card; otherwise
/// they discard two cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let artifacts: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.filter_matches(&cx.filters[0], target_player, Some(cx.source_id()), c))
        .collect();
    if artifacts.is_empty() || !choose_use(game, d, target_player, "Discard an artifact card?")? {
        discard(game, d, target_player, 2);
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, target_player, &hand, &artifacts, 1, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            discard_card(game, target_player, card);
            game.discarded_cards();
            return Some(());
        }
    }
    discard(game, d, target_player, 2);
    if d.stopped() {
        return None;
    }
    Some(())
}
