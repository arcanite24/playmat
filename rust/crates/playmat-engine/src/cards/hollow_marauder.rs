//! Hollow Marauder: "When Hollow Marauder enters the battlefield, any number of target opponents each discard a card.
//! For each of those opponents who didn't discard a card with mana value 4 or greater, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HollowMarauder.HollowMarauderEffect", apply)];

/// Each targeted opponent chooses a card to discard (in turn order from the controller), then all chosen cards are
/// discarded simultaneously. Draws one card for each targeted opponent who did not discard a card with mana value 4+.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<Seat> = cx
        .legal
        .first()
        .map(|ts| ts.iter().filter_map(|t| if let Target::Player(p) = t { Some(*p) } else { None }).collect())
        .unwrap_or_default();
    if targets.is_empty() {
        return Some(());
    }
    // Order targeted opponents in turn order starting from the controller (matching DiscardEachPlayerEffect).
    let mut ordered: Vec<Seat> = Vec::with_capacity(targets.len());
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if targets.contains(&p) && !ordered.contains(&p) {
            ordered.push(p);
        }
    }
    let mut chosen: Vec<(Seat, ObjId, u32)> = Vec::new();
    for &p in &ordered {
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let picked = choose_cards(game, d, p, &hand, &hand, 1, 1, "discard")?;
        if let Some(&card) = picked.first() {
            let mv = game.obj(card).def.mana_value();
            chosen.push((p, card, mv));
        }
    }
    let any_discarded = !chosen.is_empty();
    let mut discarded_big: Vec<Seat> = Vec::new();
    for (p, card, mv) in chosen {
        discard_card(game, p, card);
        if mv >= 4 {
            discarded_big.push(p);
        }
    }
    if any_discarded {
        game.discarded_cards();
    }
    let draw_count = ordered.iter().filter(|p| !discarded_big.contains(p)).count();
    if draw_count > 0 {
        draw(game, you, draw_count);
    }
    Some(())
}
