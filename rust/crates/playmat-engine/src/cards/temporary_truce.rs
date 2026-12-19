//! Temporary Truce: "Each player may draw up to two cards. For each card less than two a player draws this way, that
//! player gains 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TemporaryTruce.TemporaryTruceEffect", apply)];

/// In turn order starting with the controller, each player chooses 0, 1, or 2 cards to draw, then gains 2 life for
/// each card less than two chosen.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|i| (you + i) % seats).filter(|&p| !game.player(p).lost).collect();
    for p in order {
        let q = Query::Amount { min: 0, max: 2 };
        let n = loop {
            match ask(game, d, p, &q) {
                Answer::Int(k) if (0..=2).contains(&k) => break k,
                Answer::Stop => return None,
                _ => {
                    if d.stopped() {
                        return None;
                    }
                }
            }
        };
        if n > 0 {
            draw(game, p, n as usize);
        }
        let life = (2 - n) * 2;
        if life > 0 {
            gain_life(game, p, life);
        }
    }
    Some(())
}
