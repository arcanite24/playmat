//! Tempt with Vengeance: "Tempting offer - Create X 1/1 red Elemental creature tokens with haste. Each opponent may
//! create X 1/1 red Elemental creature tokens with haste. For each opponent who does, create X 1/1 red Elemental
//! creature tokens with haste."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TemptWithVengeance.TemptWithVengeanceEffect", apply).tokens(&["Elemental11HasteToken"])];

/// Creates X 1/1 red Elemental tokens with haste for the controller, lets each living opponent choose to create X,
/// then creates X additional tokens for the controller for each opponent who did.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let x = cx.item.x;
    if x <= 0 {
        return Some(());
    }
    let you = cx.controller();
    cx.create_tokens(game, d, token, x);
    if d.stopped() {
        return None;
    }
    let create_eff = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(x),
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
    let mut opponents_added = 0i32;
    let message = format!("Create {x} Elemental tokens?");
    for opp in game.opponents_of(you) {
        if game.player(opp).lost {
            continue;
        }
        if choose_use(game, d, opp, &message)? {
            opponents_added += x;
            cx.run_as(game, d, std::slice::from_ref(&create_eff), opp);
            if d.stopped() {
                return None;
            }
        }
    }
    if opponents_added > 0 {
        cx.create_tokens(game, d, token, opponents_added);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
