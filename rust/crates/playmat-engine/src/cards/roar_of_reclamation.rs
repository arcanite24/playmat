//! Roar of Reclamation: "Each player returns all artifact cards from their graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RoarOfReclamation.RoarOfReclamationEffect", apply)];

/// Each player in turn order starting from the controller returns all artifact cards from their graveyard to the
/// battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let artifacts: Vec<ObjId> = game
            .player(p)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.has_type(c, CardType::Artifact))
            .collect();
        for c in artifacts {
            if game.obj(c).zone == Zone::Graveyard {
                enter_battlefield(game, d, c, p, false);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
