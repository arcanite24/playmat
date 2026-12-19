//! Filigree Angel: "When this creature enters, you gain 3 life for each artifact you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FiligreeAngel.FiligreeAngelEffect", apply)];

/// Gains 3 life for each artifact permanent the controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == controller && game.has_type(p, CardType::Artifact))
        .count();
    gain_life(game, controller, count as i32 * 3);
    Some(())
}
