//! Battletide Alchemist: "If a source would deal damage to a player, you may prevent X of that damage, where X is the
//! number of Clerics you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "BattletideAlchemist.BattletideAlchemistEffect",
    &[EventType::DamagePlayer],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.amount > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let clerics = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == cx.controller && game.has_subtype(id, "Cleric"))
        .count() as i32;
    if clerics <= 0 {
        return Some(false);
    }
    let msg = format!("Prevent {clerics} damage to {}?", log::player(ev.player));
    if choose_use(game, d, cx.controller, &msg)? {
        cx.prevent(ev, clerics);
    }
    Some(false)
}
