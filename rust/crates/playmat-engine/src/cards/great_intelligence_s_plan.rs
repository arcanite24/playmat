//! Great Intelligence's Plan: "Draw three cards. Then target opponent faces a villainous choice -- They discard three
//! cards, or you may cast a spell from your hand without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GreatIntelligencesPlan.GreatIntelligencesPlanEffect", apply)];

/// Target opponent faces a villainous choice: discard three cards, or the controller may cast a nonland card from hand
/// without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let message =
        "Choose one: You discard three cards (Yes), or opponent may cast a free spell from their hand (No)?";
    if choose_use(game, d, opp, message)? {
        discard(game, d, opp, 3);
        if d.stopped() {
            return None;
        }
    } else {
        let hand: Vec<ObjId> =
            game.player(you).hand.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
        let card = match hand.len() {
            0 => None,
            1 => Some(hand[0]),
            _ => {
                let rule = item_rule(game, cx.item);
                choose_cards(game, d, you, &hand, &hand, 0, 1, &rule)?.first().copied()
            }
        };
        if let Some(card) = card {
            let prompt = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &prompt)? {
                cast_free(game, d, you, card);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
