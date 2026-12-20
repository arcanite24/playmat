//! Truce: "Each player may draw up to two cards. For each card less than two a player draws this way, that player
//! gains 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Truce.TruceEffect", apply)];

/// In turn order starting with the controller, each player chooses 0..=2 cards to draw and gains 2 life for each card
/// fewer than two chosen.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let q = Query::Amount { min: 0, max: 2 };
        let cards_to_draw = loop {
            match ask(game, d, p, &q) {
                Answer::Int(n) if (0..=2).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if cards_to_draw > 0 {
            draw(game, p, cards_to_draw as usize);
        }
        let life = (2 - cards_to_draw) * 2;
        if life > 0 {
            gain_life(game, p, life);
        }
    }
    Some(())
}
