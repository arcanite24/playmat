//! Rohgahh of Kher Keep: "At the beginning of your upkeep, you may pay {R}{R}{R}. If you don't, tap Rohgahh of Kher
//! Keep and all creatures named Kobolds of Kher Keep, then an opponent gains control of them. Creatures you control
//! named Kobolds of Kher Keep get +2/+2."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("RohgahhOfKherKeep.RohgahhOfKherKeepEffect", apply)];

/// Offers to pay {R}{R}{R}; if declined or unpaid, taps Rohgahh and all creatures named Kobolds of Kher Keep and gives
/// control of them to a chosen opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let paid = if choose_use(game, d, you, "Pay {R}{R}{R}?")? {
        let cost = ManaCost::parse("{R}{R}{R}").unwrap_or_default();
        let ok = pay_mana(game, d, you, &cost);
        if d.stopped() {
            return None;
        }
        ok
    } else {
        false
    };
    if paid {
        return Some(());
    }
    let opps = game.opponents_of(you);
    let opp = if opps.is_empty() {
        None
    } else {
        let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
        let chosen = loop {
            match ask(game, d, you, &q) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        Some(chosen)
    };
    let kobolds: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out && game.has_type(id, CardType::Creature) && game.obj(id).name() == "Kobolds of Kher Keep"
        })
        .collect();
    for &id in &kobolds {
        if game.obj(id).zone == Zone::Battlefield && !game.obj(id).tapped {
            tap(game, id);
        }
    }
    if cx.source_on_battlefield(game) && !game.obj(src).tapped {
        tap(game, src);
    }
    if let Some(opp) = opp {
        for &id in &kobolds {
            if game.obj(id).zone == Zone::Battlefield {
                give_control_forever(game, id, opp);
            }
        }
        if cx.source_on_battlefield(game) {
            give_control_forever(game, src, opp);
        }
    }
    Some(())
}

fn give_control_forever(game: &mut Game, id: ObjId, to: Seat) {
    let before = game.obj(id).controller;
    let zcc = game.obj(id).zcc;
    game.control_changes.push(ControlChange {
        target: id,
        zcc,
        to,
        before,
        until: ControlUntil::Forever,
    });
    if before != to {
        set_controller(game, id, to);
    }
}
