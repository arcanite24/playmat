//! Anduril, Flame of the West: "Whenever equipped creature attacks, create two tapped 1/1 white Spirit creature
//! tokens with flying. If that creature is legendary, instead create two of those tokens that are tapped and
//! attacking."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AndurilFlameOfTheWest.AndurilFlameOfTheWestEffect", apply).tokens(&["SpiritWhiteToken"])];

/// Checks whether the attacking equipped creature (or its LKI) is legendary, then creates two tapped Spirit tokens
/// that are also attacking if it is legendary.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let equipped = cx.obj(0).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = t { Some(*o) } else { None }
        })
    });
    let Some(equipped) = equipped else { return Some(()) };
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let legendary = game.has_supertype(equipped, "LEGENDARY");
    let e = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(2),
        tapped_and_attacking: legendary,
        tapped: true,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[e]);
    (!d.stopped()).then_some(())
}
