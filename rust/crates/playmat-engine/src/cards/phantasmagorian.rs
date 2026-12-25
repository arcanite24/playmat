//! Phantasmagorian: "When you cast Phantasmagorian, any player may discard three cards. If a player does, counter
//! Phantasmagorian."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Phantasmagorian.CounterSourceEffect", apply)];

/// Gives each player in turn order the option to discard three cards to counter this spell on the stack.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_name = game.obj(src).name().to_string();
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        if hand.len() < 3 {
            continue;
        }
        let message = format!("Discard three cards to counter {src_name}?");
        if !choose_use(game, d, p, &message)? {
            continue;
        }
        let chosen = choose_cards_rounds_rule(game, d, p, &hand, 3, 3, "discard")?;
        if chosen.len() == 3 {
            for c in chosen {
                if game.obj(c).zone == Zone::Hand {
                    discard_card(game, p, c);
                }
            }
            game.discarded_cards();
            if log::kept(game) {
                log::inform(game, format!("{} discards 3 cards to counter {src_name}.", log::player(p)));
            }
            if game.obj(src).zone == Zone::Stack && !cant_be_countered(game, src) {
                note_countered(game, src, src, p);
                Arc::make_mut(&mut game.stack)
                    .retain(|i| i.card != src || i.ability.is_some() || i.delayed.is_some());
                game.move_to(src, Zone::Graveyard);
            }
        }
    }
    Some(())
}
