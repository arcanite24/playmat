//! Brood Birthing: "If you control an Eldrazi Spawn, create three 0/1 colorless Eldrazi Spawn creature tokens. They
//! have 'Sacrifice this token: Add {C}.' Otherwise, create one of those tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BroodBirthing.BroodBirthingEffect", apply).tokens(&["EldraziSpawnToken"])];

/// Creates three Eldrazi Spawn tokens if the controller controls a creature with both Eldrazi and Spawn subtypes,
/// otherwise creates one.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let has_spawn = game.battlefield.iter().any(|p| {
        game.obj(*p).controller == you
            && game.has_type(*p, CardType::Creature)
            && game.has_subtype(*p, "Eldrazi")
            && game.has_subtype(*p, "Spawn")
    });
    let count = if has_spawn { 3 } else { 1 };
    cx.create_tokens(game, d, &cx.tokens[0], count);
    (!d.stopped()).then_some(())
}
