//! Mordor Trebuchet: "Whenever you attack with one or more Goblins and/or Orcs, create a 2/1 colorless Construct
//! artifact creature token with flying named Ballistic Boulder that's tapped and attacking. Sacrifice that token at
//! end of combat."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MordorTrebuchet.MordorTrebuchetEffect", apply).tokens(&["BallisticBoulderToken"])];

/// Creates a Ballistic Boulder token tapped and attacking and schedules a delayed trigger to sacrifice it at end of
/// combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let e = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
        amount: crate::card::Amount::Fixed(1),
        tapped_and_attacking: true,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: true,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[e]);
    (!d.stopped()).then_some(())
}
