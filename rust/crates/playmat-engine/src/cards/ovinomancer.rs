//! Ovinomancer: "{T}, Return Ovinomancer to its owner's hand: Destroy target creature. It can't be regenerated. That
//! creature's controller creates a 0/1 green Sheep creature token."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Ovinomancer.OvinomancerEffect", apply).tokens(&["SheepToken"])];

/// Creates a 0/1 green Sheep creature token under the targeted creature's (LKI) controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let ctrl = game.obj(target).controller;
    let e = EffectDef::CreateTokenEffect {
        token: token.clone(),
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
    cx.run_as(game, d, &[e], ctrl);
    if d.stopped() {
        return None;
    }
    Some(())
}
