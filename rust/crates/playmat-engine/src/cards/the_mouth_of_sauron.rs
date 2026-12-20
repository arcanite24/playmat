//! The Mouth of Sauron: "When The Mouth of Sauron enters, target player mills three cards. Then amass Orcs X, where
//! X is the number of instant and sorcery cards in that player's graveyard."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TheMouthOfSauron.TheMouthOfSauronEffect", apply).effects(&["new AmassEffect(1, SubType.ORC)"])];

/// Amasses Orcs equal to the number of instant and sorcery cards in the target player's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let count = game
        .player(player)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
        .count() as i32;
    super::widespread_brutality::amass(game, d, cx, count)?;
    Some(())
}
