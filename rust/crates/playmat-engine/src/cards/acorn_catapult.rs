//! Acorn Catapult: "{1}, {T}: Acorn Catapult deals 1 damage to any target. That creature's controller or that player
//! creates a 1/1 green Squirrel creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AcornCatapult.AcornCatapultEffect", apply).tokens(&["SquirrelToken"])];

/// The targeted player, or the targeted permanent's controller (or last known controller), creates a 1/1 green
/// Squirrel creature token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let player = cx.player(0).or_else(|| cx.obj(0).map(|o| game.obj(o).controller));
    let Some(player) = player else { return Some(()) };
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
    cx.run_as(game, d, &[e], player);
    (!d.stopped()).then_some(())
}
