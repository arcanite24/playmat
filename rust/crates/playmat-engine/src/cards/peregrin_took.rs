//! Peregrin Took: "If one or more tokens would be created under your control, those tokens plus an additional Food
//! token are created instead."

use super::*;
use std::cell::Cell;

thread_local! {
    static IN_PEREGRIN: Cell<bool> = const { Cell::new(false) };
}

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "PeregrinTook.PeregrinTookReplacementEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)
.effects(&["new CreateTokenEffect(new FoodToken())"])];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::CreateToken && ev.player == cx.controller && ev.amount > 0 && !IN_PEREGRIN.with(Cell::get)
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let Some(food_effect) = cx.effects.first() else {
        return Some(false);
    };
    let zcc = game.obj(cx.source).zcc;
    let item = StackItem::spell(cx.source, cx.controller);
    IN_PEREGRIN.with(|f| f.set(true));
    apply_each_effect(game, d, &item, std::slice::from_ref(food_effect), &[], (cx.source, zcc));
    IN_PEREGRIN.with(|f| f.set(false));
    if d.stopped() {
        return None;
    }
    Some(false)
}
