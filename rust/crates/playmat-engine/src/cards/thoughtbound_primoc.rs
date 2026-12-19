//! Thoughtbound Primoc: "At the beginning of your upkeep, if a player controls more Wizards than each other player,
//! the player who controls the most Wizards gains control of Thoughtbound Primoc."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ThoughtboundPrimoc.ThoughtboundPrimocEffect", apply),
    Handler::condition("ThoughtboundPrimoc.OnePlayerHasTheMostWizards", one_player_has_most_wizards),
];

/// Gives permanent control of Thoughtbound Primoc to the player who controls strictly more Wizards than each other
/// player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(new_ctrl) = player_with_most_wizards(game, you) else {
        return Some(());
    };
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
        if log::kept(game) {
            let line = format!("{} got control of {}", log::player(new_ctrl), log::object(game, src));
            log::inform(game, line);
        }
    }
    refresh_control(game);
    Some(())
}

fn one_player_has_most_wizards(game: &Game, you: Seat, _source: ObjId) -> bool {
    player_with_most_wizards(game, you).is_some()
}

fn player_with_most_wizards(game: &Game, you: Seat) -> Option<Seat> {
    let mut max = i32::MIN;
    let mut best: Option<Seat> = None;
    let n = game.seats();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let wizards = game
            .battlefield
            .iter()
            .filter(|&&id| {
                !game.obj(id).phased_out && game.obj(id).controller == p && game.has_subtype(id, "Wizard")
            })
            .count() as i32;
        if wizards > max {
            max = wizards;
            best = Some(p);
        } else if wizards == max {
            best = None;
        }
    }
    best
}
