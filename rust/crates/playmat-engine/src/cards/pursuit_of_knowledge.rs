//! Pursuit of Knowledge: "If you would draw a card, you may put a study counter on Pursuit of Knowledge instead.
//! Remove three study counters from Pursuit of Knowledge, Sacrifice Pursuit of Knowledge: Draw seven cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "PursuitOfKnowledge.PursuitOfKnowledgeEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard
        && ev.player == cx.controller
        && game.obj(cx.source).zone == Zone::Battlefield
}

fn replace(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    if choose_use(game, d, cx.controller, "Add a study counter instead of drawing a card?")? {
        add_counters_by(game, cx.source, "study", 1, Some(cx.controller));
        return Some(true);
    }
    Some(false)
}
