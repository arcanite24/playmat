//! Underrealm Lich: "If you would draw a card, instead look at the top three cards of your library, then put one
//! into your hand and the rest into your graveyard. Pay 4 life: Underrealm Lich gains indestructible until end of turn.
//! Tap it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "UnderrealmLich.UnderrealmLichReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)
.effects(&["new LookLibraryAndPickControllerEffect(3, 1, PutCards.HAND, PutCards.GRAVEYARD)"])];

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
