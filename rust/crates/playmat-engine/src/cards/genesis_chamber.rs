//! Genesis Chamber: "Whenever a nontoken creature enters, if Genesis Chamber is untapped, that creature's controller
//! creates a 1/1 colorless Myr artifact creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GenesisChamber.GenesisChamberEffect", apply).tokens(&["MyrToken"])];

/// Creates a 1/1 colorless Myr artifact creature token under the entering creature's controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(entering) = cx.item.entering.or_else(|| cx.obj(0)) else {
        return Some(());
    };
    let ctrl = game.obj(entering).controller;
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let effect = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(1),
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
    cx.run_as(game, d, &[effect], ctrl);
    if d.stopped() {
        return None;
    }
    Some(())
}
