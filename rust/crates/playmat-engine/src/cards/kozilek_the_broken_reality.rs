//! Kozilek, the Broken Reality: "When you cast this spell, up to two target players each manifest two cards from
//! their hands. For each card manifested this way, you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KozilekTheBrokenReality.KozilekTheBrokenRealityEffect", apply)];

/// Each targeted player manifests two cards from their hand (or their entire hand if smaller), and the controller
/// draws a card for each card manifested this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<Seat> = cx
        .legal
        .first()
        .map(|ts| ts.iter().filter_map(|t| if let Target::Player(p) = t { Some(*p) } else { None }).collect())
        .unwrap_or_default();
    let mut to_draw = 0usize;
    for seat in targets {
        let hand = game.player(seat).hand.clone();
        let amount = 2.min(hand.len());
        if amount == 0 {
            continue;
        }
        let chosen = choose_cards(game, d, seat, &hand, &hand, amount, amount, "to manifest")?;
        let made = manifest(game, d, seat, &chosen, false);
        if d.stopped() {
            return None;
        }
        to_draw += made.len();
    }
    if to_draw > 0 {
        draw(game, you, to_draw);
    }
    Some(())
}
