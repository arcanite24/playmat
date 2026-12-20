//! Tamiyo Meets the Story Circle:
//! - Chapter II: "Discard any number of cards, then investigate twice for each card discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "TamiyoMeetsTheStoryCircle.TamiyoMeetsTheStoryCircleMinusTwoEffect",
    apply,
)
.effects(&["new InvestigateEffect()"])];

/// Lets the controller discard any number of cards from hand, then investigates twice for each card discarded.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let discarded = if hand.is_empty() {
        0
    } else {
        let chosen = choose_cards_rounds_rule(game, d, you, &hand, 0, usize::MAX, "discard")?;
        let count = chosen.len();
        for c in chosen {
            discard_card(game, you, c);
        }
        if count > 0 {
            game.discarded_cards();
        }
        count
    };
    for _ in 0..(discarded * 2) {
        cx.run(game, d, cx.effects);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
