//! Loxodon Peacekeeper: "At the beginning of your upkeep, the player with the lowest life total gains control of
//! Loxodon Peacekeeper. If two or more players are tied for lowest life total, you choose one of them, and that
//! player gains control of Loxodon Peacekeeper."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("LoxodonPeacekeeper.LoxodonPeacekeeperEffect", apply)];

/// Gives control of Loxodon Peacekeeper to the player with the lowest life total (controller chooses on a tie).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let in_range: Vec<Seat> =
        (0..seats).map(|offset| (you + offset) % seats).filter(|&p| !game.player(p).lost).collect();
    if in_range.is_empty() {
        return Some(());
    }
    let low_life = in_range.iter().map(|&p| game.player(p).life).min()?;
    let tied: Vec<Seat> = in_range.into_iter().filter(|&p| game.player(p).life == low_life).collect();
    let new_ctrl = if tied.len() > 1 {
        let q = Query::Target { players: tied.clone(), objs: Vec::new(), required: true };
        loop {
            match ask(game, d, you, &q) {
                Answer::Player(p) if tied.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    } else {
        tied[0]
    };
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(ControlChange {
        target: src,
        zcc,
        to: new_ctrl,
        before,
        until: ControlUntil::Forever,
    });
    if before != new_ctrl {
        set_controller(game, src, new_ctrl);
    }
    refresh_control(game);
    if log::kept(game) {
        log::inform(
            game,
            format!("{} has gained control of {}", log::player(new_ctrl), log::object(game, src)),
        );
    }
    Some(())
}
