//! Rogue Skycaptain: "Flying. At the beginning of your upkeep, put a wage counter on Rogue Skycaptain. You may pay {2}
//! for each wage counter on it. If you don't, remove all wage counters from Rogue Skycaptain and an opponent gains
//! control of it."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("RogueSkycaptain.RogueSkycaptainEffect", apply)];

/// Adds a wage counter, asks controller to pay {2} per wage counter, and otherwise removes all wage counters and gives
/// control of Rogue Skycaptain to an opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    add_counters_by(game, src, "wage", 1, Some(you));
    let wages = game.obj(src).counter("wage");
    let cost = ManaCost::parse(&format!("{{{}}}", 2 * wages.max(0))).unwrap_or_default();
    if !pay_mana(game, d, you, &cost) {
        if d.stopped() {
            return None;
        }
        game.obj_mut(src).counters.retain(|(k, _)| k != "wage");
        let opps = game.opponents_of(you);
        let opp = if opps.is_empty() {
            None
        } else if opps.len() == 1 {
            Some(opps[0])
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
        if let Some(opp) = opp {
            if cx.source_on_battlefield(game) {
                let before = game.obj(src).controller;
                let zcc = game.obj(src).zcc;
                game.control_changes.push(ControlChange {
                    target: src,
                    zcc,
                    to: opp,
                    before,
                    until: ControlUntil::Forever,
                });
                if before != opp {
                    set_controller(game, src, opp);
                }
                refresh_control(game);
            }
        }
    }
    Some(())
}
