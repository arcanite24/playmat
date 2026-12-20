//! Leadership Vacuum: "Target player returns each commander they control from the battlefield to the command zone.
//! Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LeadershipVacuum.LeadershipVacuumEffect", apply)];

/// Moves every active commander the targeted player controls on the battlefield to the command zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let commanders: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == player && !o.phased_out && o.is_commander
        })
        .collect();
    for c in commanders {
        game.move_to(c, Zone::Command);
    }
    Some(())
}
