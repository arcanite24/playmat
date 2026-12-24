//! Rite of the Raging Storm: "Creatures named Lightning Rager can't attack you or planeswalkers you control. At the
//! beginning of each player's upkeep, that player creates a 5/1 red Elemental creature token named Lightning Rager. It
//! has trample, haste, and 'At the beginning of the end step, sacrifice this creature.'"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RiteOfTheRagingStorm.RiteOfTheRagingStormEffect", apply).tokens(&["LightningRagerToken"])];

/// Active player creates a Lightning Rager token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let e = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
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
    if d.stopped() {
        return None;
    }
    Some(())
}
