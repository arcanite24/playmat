//! Tomorrow, Azami's Familiar: "If you would draw a card, look at the top three cards of your library instead.
//! Put one of those cards into your hand and the rest on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "TomorrowAzamisFamiliar.TomorrowAzamisFamiliarReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)
.effects(&["new LookLibraryAndPickControllerEffect(3, 1, PutCards.HAND, PutCards.BOTTOM_ANY)"])];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let item = StackItem::spell(cx.source, cx.controller);
    apply_each_effect(game, d, &item, cx.effects, &[], (cx.source, game.obj(cx.source).zcc));
    if d.stopped() {
        return None;
    }
    Some(true)
}
