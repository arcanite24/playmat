//! Mind Maggots: "When Mind Maggots enters, discard any number of creature cards. For each card discarded this way,
//! put two +1/+1 counters on Mind Maggots."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindMaggots.MindMaggotsEffect", apply)];

/// Lets the controller discard any number of creature cards, then puts two +1/+1 counters on Mind Maggots for each
/// card discarded this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Creature))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &possible, 0, usize::MAX, &rule)?;
    let mut discarded = 0i32;
    for c in chosen {
        if game.obj(c).zone == Zone::Hand {
            discard_card(game, you, c);
            discarded += 1;
        }
    }
    if discarded > 0 {
        game.discarded_cards();
    }
    let counters = discarded * 2;
    if counters >= 1 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", counters, Some(you));
    }
    Some(())
}
