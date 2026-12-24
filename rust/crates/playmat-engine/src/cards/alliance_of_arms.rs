//! Alliance of Arms: "Join forces: Starting with you, each player may pay any amount of mana. Each player creates X
//! 1/1 white Soldier creature tokens, where X is the total amount of mana paid this way."

use super::*;
use crate::card::{Amount, ManaCost};

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AllianceOfArms.AllianceOfArmsEffect", apply).tokens(&["SoldierToken"])];

/// Asks `seat` to pay any amount of generic mana (`ManaUtil.playerPaysXGenericMana`); returns None if stopped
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

/// Starting with the controller, each living player pays any amount of generic mana; then each living player creates
/// that many 1/1 white Soldier tokens
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats: Vec<Seat> =
        (0..game.seats()).map(|k| (you + k) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    let mut x_sum = 0;
    for &seat in &seats {
        x_sum += pay_x_generic(game, d, seat)?;
    }
    if x_sum > 0 {
        let token_effect = EffectDef::CreateTokenEffect {
            token: cx.tokens[0].clone(),
            amount: Amount::Fixed(x_sum),
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        for &seat in &seats {
            if game.player(seat).lost {
                continue;
            }
            cx.run_as(game, d, std::slice::from_ref(&token_effect), seat);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
