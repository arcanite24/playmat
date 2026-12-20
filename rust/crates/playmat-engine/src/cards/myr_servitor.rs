//! Myr Servitor: "At the beginning of your upkeep, if Myr Servitor is on the battlefield, each player returns all
//! cards named Myr Servitor from their graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MyrServitor.MyrServitorReturnEffect", apply)];

/// In turn order starting with the controller, each living player returns every card named "Myr Servitor" from their
/// graveyard to the battlefield under their control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|k| (you + k) % seats).filter(|&p| !game.player(p).lost).collect();
    for p in order {
        let servitors: Vec<ObjId> = game
            .player(p)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.obj(c).name() == "Myr Servitor")
            .collect();
        for c in servitors {
            if game.obj(c).zone == Zone::Graveyard {
                put_onto_battlefield(game, d, c, p);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
