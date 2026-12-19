//! Shared Trauma: "Join forces - Starting with you, each player may pay any amount of mana. Each player mills X cards,
//! where X is the total amount of mana paid this way."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("SharedTrauma.SharedTraumaEffect", apply)];

/// Asks `seat` to pay any amount of generic mana (`ManaUtil.playerPaysXGenericMana`); returns None if stopped.
fn pay_x_generic(game: &mut Game, d: &mut dyn Decider, seat: Seat) -> Option<i32> {
    let x = loop {
        match ask(game, d, seat, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if x > 0 {
        let cost = ManaCost { generic: x as u32, ..ManaCost::default() };
        let before = game.clone();
        if !pay_mana(game, d, seat, &cost) {
            if d.stopped() {
                return None;
            }
            *game = before;
            return Some(0);
        }
    }
    if log::kept(game) {
        let line = format!("{} pays {{{x}}}.", log::player(seat));
        log::inform(game, line);
    }
    Some(x)
}

/// Starting with the controller, each living player may pay any amount of generic mana; then each living player mills
/// that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats: Vec<Seat> = (0..game.seats()).map(|i| (you + i) % game.seats()).filter(|p| !game.player(*p).lost).collect();
    let mut total = 0i32;
    for seat in &seats {
        total += pay_x_generic(game, d, *seat)?;
    }
    if total > 0 {
        let n = total as usize;
        for seat in seats {
            let top: Vec<ObjId> = game.player(seat).library.iter().take(n).copied().collect();
            note(game, EventKind::Milled, Some(seat), None, None, top.len() as i32);
            for c in top {
                game.move_to(c, Zone::Graveyard);
            }
        }
    }
    Some(())
}
