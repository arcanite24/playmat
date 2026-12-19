//! Minds Aglow: "Join forces - Starting with you, each player may pay any amount of mana. Each player draws X cards,
//! where X is the total amount of mana paid this way."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindsAglow.MindsAglowEffect", apply)];

/// Asks `seat` to pay any amount of generic mana (`ManaUtil.playerPaysXGenericMana`). Does not roll back tapped
/// lands if the payment fails.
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
        let line = format!("{} pays {{{x}}}.", log::player(seat));
        log::inform(game, line);
    }
    Some(x)
}

/// Starting with the controller, each living player may pay any amount of generic mana; then each living player
/// draws cards equal to the total mana paid.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats: Vec<Seat> = (0..game.seats())
        .map(|k| (you + k) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    let mut x_sum = 0i32;
    for &seat in &seats {
        x_sum += pay_x_generic(game, d, seat)?;
    }
    if x_sum > 0 {
        for &seat in &seats {
            if game.player(seat).lost {
                continue;
            }
            draw(game, seat, x_sum as usize);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
