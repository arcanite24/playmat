//! Liege of the Hollows: "When this creature dies, each player may pay any amount of mana. Then each player creates a
//! number of 1/1 green Squirrel creature tokens equal to the amount of mana they paid this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LiegeOfTheHollows.LiegeOfTheHollowsEffect", apply).tokens(&["SquirrelToken"])];

/// Asks each living player in turn order to pay any amount of generic mana, then creates that many Squirrel tokens
/// under each player's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let order: Vec<Seat> = (0..game.seats())
        .map(|offset| (you + offset) % game.seats())
        .filter(|&s| !game.player(s).lost)
        .collect();
    let mut paid: Vec<(Seat, i32)> = Vec::new();
    for &p in &order {
        let n = loop {
            match ask(game, d, p, &Query::Amount { min: 0, max: i32::MAX }) {
                Answer::Int(n) if n >= 0 => break n,
                Answer::Bool(false) => break 0,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if n > 0 {
            let cost = ManaCost { generic: n as u32, ..ManaCost::default() };
            if pay_mana(game, d, p, &cost) {
                paid.push((p, n));
            } else if d.stopped() {
                return None;
            }
        }
    }
    if let Some(token) = cx.tokens.first() {
        for (p, n) in paid {
            let effect = EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: Amount::Fixed(n),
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
            cx.run_as(game, d, &[effect], p);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
