//! Brood Sliver: "Whenever a Sliver deals combat damage to a player, its controller may create a 1/1 colorless Sliver
//! creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BroodSliver.BroodSliverEffect", apply).tokens(&["SliverToken"])];

/// Lets the Sliver's controller choose whether to create a 1/1 colorless Sliver creature token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(owner) = cx.player(0) else { return Some(()) };
    if choose_use(game, d, owner, "create a 1/1 colorless Sliver creature token")? {
        if let Some(token) = cx.tokens.first() {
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
            cx.run_as(game, d, &[e], owner);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
