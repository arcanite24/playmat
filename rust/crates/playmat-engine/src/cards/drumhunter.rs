//! Drumhunter: "At the beginning of your end step, if you control a creature with power 5 or greater, you may draw
//! a card. {T}: Add {C}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Drumhunter.DrumHunterTriggeredAbility",
    "new BeginningOfEndStepTriggeredAbility(TargetController.YOU, new DrawCardSourceControllerEffect(1), true)",
    controls_power_5_or_greater,
)];

/// Intervening "if": you control a creature with power 5 or greater.
fn controls_power_5_or_greater(game: &Game, t: &StackItem) -> bool {
    game.battlefield.iter().any(|o| {
        game.obj(*o).controller == t.controller
            && game.has_type(*o, CardType::Creature)
            && game.power_toughness(*o).0 >= 5
    })
}
