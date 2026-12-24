//! Loyal Apprentice: "Lieutenant - At the beginning of combat on your turn, if you control your commander, create
//! a 1/1 colorless Thopter artifact creature token with flying. That token gains haste until end of turn."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LoyalApprentice.LoyalApprenticeEffect", apply).tokens(&["ThopterColorlessToken"])];

/// Creates a 1/1 colorless Thopter artifact creature token with flying that gains haste until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let e = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: true,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}
