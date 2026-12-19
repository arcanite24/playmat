//! Mana-Charged Dragon: "Flying, trample. Join forces - Whenever Mana-Charged Dragon attacks or blocks, each player
//! starting with you may pay any amount of mana. Mana-Charged Dragon gets +X/+0 until end of turn, where X is the
//! total amount of mana paid this way."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaChargedDragon.ManaChargedDragonEffect", apply)];

/// Asks `seat` to pay any amount of generic mana (`ManaUtil.playerPaysXGenericMana`); leaves tapped lands tapped if
/// unpaid, and returns `None` if the decider stopped.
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
        if !pay_mana(game, d, seat, &cost) {
            if d.stopped() {
                return None;
            }
            return Some(0);
        }
    }
    if log::kept(game) {
        log::inform(game, format!("{} pays {{{x}}}.", log::player(seat)));
    }
    Some(x)
}

/// Starting with the controller, each living player may pay any amount of generic mana; boosts source +X/+0 until end
/// of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats: Vec<Seat> =
        (0..game.seats()).map(|k| (you + k) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    let mut x_sum = 0;
    for seat in seats {
        x_sum += pay_x_generic(game, d, seat)?;
    }
    if x_sum > 0 && cx.source_on_battlefield(game) {
        boost(game, cx.source_id(), x_sum, 0, Duration::EndOfTurn);
    }
    Some(())
}
