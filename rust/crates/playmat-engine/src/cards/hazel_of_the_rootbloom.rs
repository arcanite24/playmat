//! Hazel of the Rootbloom: "At the beginning of your end step, create a token that's a copy of target token you
//! control. If that token is a Squirrel, instead create two tokens that are copies of it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HazelOfTheRootbloom.HazelOfTheRootbloomEffect", apply)];

/// Creates one token copy of the targeted token, or two copies if it is a Squirrel.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let count = if game.has_subtype(target, "Squirrel") { 2 } else { 1 };
    let e = EffectDef::CreateTokenCopyTargetEffect {
        number: Some(Amount::Fixed(count)),
        becomes_artifact: false,
        not_legendary: false,
        add_types: Vec::new(),
        haste: false,
        flying: false,
        power: None,
        toughness: None,
        only_subtype: None,
        add_subtypes: Vec::new(),
        only_color: Vec::new(),
        abilities: Vec::new(),
        legendary: false,
        tapped: false,
        attacking: false,
    };
    cx.run(game, d, &[e]);
    (!d.stopped()).then_some(())
}
