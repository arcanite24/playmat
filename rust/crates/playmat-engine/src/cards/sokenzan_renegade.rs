//! Sokenzan Renegade: "At the beginning of your upkeep, if a player has more cards in hand than each other player,
//! the player who has the most cards in hand gains control of Sokenzan Renegade."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SokenzanRenegade.SokenzanRenegadeEffect", apply),
    Handler::condition("SokenzanRenegade.OnePlayerHasTheMostCards", one_player_has_most_cards),
];

fn player_with_most_cards(game: &Game, you: Seat) -> Option<Seat> {
    let mut max = usize::MIN;
    let mut found = None;
    let mut initialized = false;
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let cards = game.player(p).hand.len();
        if !initialized || cards > max {
            max = cards;
            found = Some(p);
            initialized = true;
        } else if cards == max {
            found = None;
        }
    }
    found
}

fn one_player_has_most_cards(game: &Game, you: Seat, _source: ObjId) -> bool {
    player_with_most_cards(game, you).is_some()
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let Some(new_ctrl) = player_with_most_cards(game, you) else { return Some(()) };
    let src = cx.source_id();
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc,
        to: new_ctrl,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != new_ctrl {
        set_controller(game, src, new_ctrl);
    }
    refresh_control(game);
    if you != new_ctrl && log::kept(game) {
        let line = format!("{} got control of {}", log::player(new_ctrl), log::object(game, src));
        log::inform(game, line);
    }
    Some(())
}
