//! The Endstone: "Whenever you play a land or cast a spell, draw a card. At the beginning of your end step, your life
//! total becomes half your starting life total, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheEndstone.TheEndstoneEffect", apply)];

/// Sets the controller's life total to half the game's starting life total, rounded up (`TheEndstoneEffect.apply`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let to = game.starting_life / 2 + game.starting_life % 2;
    super::set_player_life_source_effect::set_life(game, cx.controller(), to);
    Some(())
}
