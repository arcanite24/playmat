//! Minas Tirith Garrison: "Minas Tirith Garrison's power is equal to the number of cards in your hand. Whenever
//! Minas Tirith Garrison attacks, you may tap any number of untapped Humans you control. Draw a card for each Human
//! tapped this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MinasTirithGarrison.MinasTirithGarrisonEffect", apply)];

/// Chooses any number of untapped Humans you control, taps them, and draws a card for each Human tapped this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == you && !o.tapped && game.has_subtype(p, "Human")
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, usize::MAX, &rule)?;
    if chosen.is_empty() {
        return Some(());
    }
    let mut tapped_amount = 0usize;
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield && !game.obj(p).tapped {
            tap(game, p);
            tapped_amount += 1;
        }
    }
    if tapped_amount > 0 {
        draw(game, you, tapped_amount);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
