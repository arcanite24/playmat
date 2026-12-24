//! Herald of Leshrac: "Cumulative upkeep - Gain control of a land you don't control. Herald of Leshrac gets +1/+1 for
//! each land you control but don't own. When Herald of Leshrac leaves the battlefield, each player gains control of
//! each land they own that you control."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("HeraldOfLeshrac.HeraldOfLeshracCumulativeCost", can_pay, pay),
    Handler::effect("HeraldOfLeshrac.HeraldOfLeshracLeavesEffect", return_lands),
];

fn stealable_lands(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller != seat && game.has_type(id, CardType::Land))
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !stealable_lands(game, cx.seat).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let cands = stealable_lands(game, cx.seat);
    if cands.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &cands,
        &cands,
        1,
        1,
        "Gain control of a land you don't control",
    )?;
    let Some(&land) = chosen.first() else {
        return Some(false);
    };
    if game.obj(land).zone != Zone::Battlefield {
        return Some(false);
    }
    let zcc = game.obj(land).zcc;
    let before = game.obj(land).controller;
    game.control_changes.push(ControlChange {
        target: land,
        zcc,
        to: cx.seat,
        before,
        until: ControlUntil::Forever,
    });
    if before != cx.seat {
        set_controller(game, land, cx.seat);
    }
    refresh_control(game);
    Some(true)
}

fn return_lands(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == you && o.owner != you && game.has_type(id, CardType::Land)
        })
        .collect();
    for land in lands {
        let (owner, before, zcc) = {
            let o = game.obj(land);
            (o.owner, o.controller, o.zcc)
        };
        game.control_changes.push(ControlChange {
            target: land,
            zcc,
            to: owner,
            before,
            until: ControlUntil::Forever,
        });
        if before != owner {
            set_controller(game, land, owner);
        }
    }
    refresh_control(game);
    Some(())
}
