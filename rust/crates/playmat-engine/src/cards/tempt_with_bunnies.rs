//! Tempt with Bunnies: "Tempting offer - Draw a card and create a 1/1 white Rabbit creature token. Then each opponent
//! may draw a card and create a 1/1 white Rabbit creature token. For each opponent who does, you draw a card and you
//! create a 1/1 white Rabbit creature token."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TemptWithBunnies.TemptWithBunniesEffect", apply).tokens(&["RabbitToken"])];

/// Draws a card and creates a Rabbit token, offers the same to each opponent, then repeats once for each opponent
/// who accepted.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(tok) = cx.tokens.first() else {
        return Some(());
    };
    draw(game, you, 1);
    cx.create_tokens(game, d, tok, 1);
    if d.stopped() {
        return None;
    }
    let mut accepted = 0i32;
    for opp in game.opponents_of(you) {
        if choose_use(game, d, opp, "Draw a card and create a Rabbit token?")? {
            draw(game, opp, 1);
            accepted += 1;
            let e = EffectDef::CreateTokenEffect {
                token: tok.clone(),
                amount: Amount::Fixed(1),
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
            cx.run_as(game, d, &[e], opp);
            if d.stopped() {
                return None;
            }
        }
    }
    if accepted > 0 {
        draw(game, you, accepted as usize);
        cx.create_tokens(game, d, tok, accepted);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
