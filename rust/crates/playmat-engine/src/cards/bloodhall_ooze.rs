//! Bloodhall Ooze: "At the beginning of your upkeep, if you control a black permanent, you may put a +1/+1 counter
//! on Bloodhall Ooze. At the beginning of your upkeep, if you control a green permanent, you may put a +1/+1 counter
//! on Bloodhall Ooze."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "BloodhallOoze.BloodhallOozeTriggeredAbility1",
        "new BeginningOfUpkeepTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), true)",
        controls_black,
    ),
    Handler::trigger(
        "BloodhallOoze.BloodhallOozeTriggeredAbility2",
        "new BeginningOfUpkeepTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), true)",
        controls_green,
    ),
];

fn controls_color(game: &Game, you: Seat, color: Color) -> bool {
    game.battlefield
        .iter()
        .any(|&id| game.obj(id).controller == you && game.colors(id).contains(&color))
}

fn controls_black(game: &Game, item: &StackItem) -> bool {
    controls_color(game, item.controller, Color::B)
}

fn controls_green(game: &Game, item: &StackItem) -> bool {
    controls_color(game, item.controller, Color::G)
}
