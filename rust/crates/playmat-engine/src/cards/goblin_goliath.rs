//! Goblin Goliath: "When Goblin Goliath enters, create a number of 1/1 red Goblin creature tokens equal to the
//! number of opponents you have. {3}{R}, {T}: If a source you control would deal damage to an opponent this turn,
//! it deals double that damage to that player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GoblinGoliath.GoblinGoliathDamageEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// `game.getControllerId(id)`: a spell's controller on or resolving from the stack, else the object's controller.
fn source_controller(game: &Game, id: ObjId) -> Seat {
    game.resolving_item
        .as_ref()
        .filter(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
        .or_else(|| game.stack.iter().rev().find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none()))
        .map_or(game.obj(id).controller, |i| i.controller)
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.opponent(ev.player) && ev.source.is_some_and(|s| source_controller(game, s) == cx.controller)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
