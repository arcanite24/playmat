//! Words of Wilding: "{1}: The next time you would draw a card this turn, create a 2/2 green Bear creature token
//! instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "WordsOfWilding.WordsOfWildingEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)
.effects(&["new CreateTokenEffect(new BearToken())"])];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard && ev.player == cx.controller && cx.left(game, 1) > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    cx.set_left(game, 0);
    let zcc = game.obj(cx.source).zcc;
    let item = StackItem::spell(cx.source, cx.controller);
    apply_each_effect(game, d, &item, cx.effects, &[], (cx.source, zcc));
    if d.stopped() {
        return None;
    }
    Some(true)
}
