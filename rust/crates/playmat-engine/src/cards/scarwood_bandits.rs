//! Scarwood Bandits: "{2}{G}, {T}: Unless an opponent pays {2}, gain control of target artifact for as long as
//! Scarwood Bandits remains on the battlefield."

use super::*;
use crate::card::ManaCost;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("ScarwoodBandits.DoUnlessAnyOpponentPaysEffect", apply)];

/// Offers each opponent in turn order a chance to pay {2} to prevent the control change; if nobody pays and the
/// source and target are still on the battlefield, gains control of the target artifact while the source remains on
/// the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_name = game.obj(src).name().to_string();
    let message = format!(
        "Pay {{2}} to prevent (gain control of target artifact for as long as {} remains on the battlefield)?",
        src_name
    );
    let Ok(cost) = ManaCost::parse("{2}") else {
        return Some(());
    };
    let seats = game.seats();
    let mut prevented = false;
    for k in 1..seats {
        let p = (you + k) % seats;
        if game.player(p).lost || !can_pay(game, p, &cost) {
            continue;
        }
        if !choose_use(game, d, p, &message)? {
            continue;
        }
        let before = game.clone();
        let paid = pay_mana(game, d, p, &cost);
        if d.stopped() {
            return None;
        }
        if paid {
            if log::kept(game) {
                log::inform(game, format!("{} pays the cost to prevent the effect.", log::player(p)));
            }
            prevented = true;
            break;
        }
        *game = before;
    }
    if prevented || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let before = game.obj(target).controller;
    let target_zcc = game.obj(target).zcc;
    game.control_changes.push(ControlChange {
        target,
        zcc: target_zcc,
        to: you,
        before,
        until: ControlUntil::SourceLeaves(src, cx.source.1),
    });
    if before != you {
        set_controller(game, target, you);
    }
    refresh_control(game);
    Some(())
}
