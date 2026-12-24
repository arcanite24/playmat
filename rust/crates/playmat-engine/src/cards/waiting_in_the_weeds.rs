//! Waiting in the Weeds: "Each player creates a 1/1 green Cat creature token for each untapped Forest they control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WaitingInTheWeeds.WaitingInTheWeedsEffect", apply).tokens(&["GreenCatToken"])];

/// For each player in turn order starting with the controller, creates one 1/1 green Cat token per untapped Forest
/// they control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let you = cx.controller();
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let amount = game
            .battlefield
            .iter()
            .filter(|&&o| game.obj(o).controller == p && !game.obj(o).tapped && game.has_subtype(o, "Forest"))
            .count() as i32;
        if amount > 0 {
            let e = EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: crate::card::Amount::Fixed(amount),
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
            cx.run_as(game, d, &[e], p);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
