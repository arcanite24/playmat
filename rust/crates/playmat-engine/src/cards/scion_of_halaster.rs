//! Scion of Halaster: "Commander creatures you own have 'The first time you would draw a card each turn, instead
//! look at the top two cards of your library. Put one of them into your graveyard and the other back on top of your
//! library. Then draw a card.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "ScionOfHalaster.ScionOfHalasterReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)
.effects(&["new LookLibraryAndPickControllerEffect(2, 1, PutCards.GRAVEYARD, PutCards.TOP_ANY)"])];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard && ev.player == cx.controller && game.player(ev.player).drawn == 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let item = StackItem::spell(cx.source, cx.controller);
    apply_each_effect(game, d, &item, cx.effects, &[], (cx.source, game.obj(cx.source).zcc));
    if d.stopped() {
        return None;
    }
    draw_one_d(game, Some(d), ev.player, &ev.applied);
    if d.stopped() {
        return None;
    }
    Some(true)
}
