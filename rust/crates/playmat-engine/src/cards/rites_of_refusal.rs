//! Rites of Refusal: "Discard any number of cards. Counter target spell unless its controller pays {3} for each card
//! discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RitesOfRefusal.RitesOfRefusalEffect", apply)];

/// Discards any number of cards from hand, then counters the target spell unless its controller pays {3} per card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let chosen = if hand.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds_rule(game, d, you, &hand, 0, usize::MAX, "discard")?
    };
    for &c in &chosen {
        discard_card(game, you, c);
    }
    if !chosen.is_empty() {
        game.discarded_cards();
    }
    let cost = 3 * chosen.len() as i32;
    let e = EffectDef::CounterUnlessPaysEffect {
        cost: Vec::new(),
        generic: Some(Amount::Fixed(cost)),
        exile: false,
        if_they_do: Vec::new(),
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}
