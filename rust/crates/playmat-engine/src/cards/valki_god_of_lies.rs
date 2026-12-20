//! Valki, God of Lies: "When Valki enters, each opponent reveals their hand. For each opponent, exile a creature card
//! they revealed this way until Valki leaves the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ValkiGodOfLies.ValkiGodOfLiesRevealExileEffect", apply)];

/// Each opponent reveals their hand; for each non-empty hand, the controller chooses a creature card to exile until
/// Valki leaves the battlefield (returning to its owner's hand when Valki leaves).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let rule = item_rule(game, cx.item);
    let mut cards_to_exile = Vec::new();
    for opp in game.opponents_of(you) {
        let hand = game.player(opp).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let look = crate::state::LookedAt {
            viewer: you,
            source: src,
            zcc: game.obj(src).zcc,
            bare: false,
            cards: hand.clone(),
        };
        game.looked_at.push(look);
        let possible: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
        let chosen = choose_cards(game, d, you, &hand, &possible, 1, 1, &rule)?;
        if cx.source_on_battlefield(game) {
            cards_to_exile.extend(chosen);
        }
    }
    for c in cards_to_exile {
        if game.obj(c).zone == Zone::Hand {
            game.move_to(c, Zone::Exile);
            game.exiled_until_leaves.push((src, zcc, c));
            game.return_to_hand.push(c);
        }
    }
    Some(())
}
