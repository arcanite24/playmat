//! Ewok Ambush: "Create two 1/1 green Ewok creature tokens. Those tokens gain haste until end of turn."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("EwokAmbush.EwokAmbushCreateTokenEffect", apply)
    .tokens(&["EwokToken"])];

/// Creates two 1/1 green Ewok creature tokens and grants them haste until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let e = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
        amount: Amount::Fixed(2),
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
