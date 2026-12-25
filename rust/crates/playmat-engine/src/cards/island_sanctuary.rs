//! Island Sanctuary: "If you would draw a card during your draw step, instead you may skip that draw. If you do,
//! until your next turn, you can't be attacked except by creatures with flying and/or islandwalk."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "IslandSanctuary.IslandSanctuaryEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)
.filters(&["notFlyingorIslandwalkCreatures"])];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard
        && ev.player == cx.controller
        && game.step == Some(Step::Draw)
        && game.active == Some(cx.controller)
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let message = "Skip draw card? (If you do, until your next turn, you can't be attacked except by creatures with flying and/or islandwalk)";
    if !choose_use(game, d, cx.controller, message)? {
        return Some(false);
    }
    let Some(filter) = cx.filters.first() else {
        return Some(false);
    };
    game.cant_attack_you_until_turn
        .push((cx.controller, filter.clone(), cx.source));
    Some(true)
}
