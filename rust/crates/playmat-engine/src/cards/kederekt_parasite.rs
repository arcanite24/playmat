//! Kederekt Parasite: "Whenever an opponent draws a card, if you control a red permanent, you may have Kederekt
//! Parasite deal 1 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "KederektParasite.KederektParasiteTriggeredAbility",
    "new DrawCardOpponentTriggeredAbility(new DamageTargetEffect(1), true, true)",
    controls_red_permanent,
)];

/// Intervening "if you control a red permanent" (checked on trigger and on resolution).
fn controls_red_permanent(game: &Game, t: &StackItem) -> bool {
    let you = t.controller;
    game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        !o.phased_out && o.controller == you && game.colors(id).contains(&crate::card::Color::R)
    })
}
