//! Tymna the Weaver: "Lifelink. At the beginning of your postcombat main phase, you may pay X life, where X is the
//! number of opponents that were dealt combat damage this turn. If you do, draw X cards. Partner."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TymnaTheWeaver.TymnaTheWeaverEffect", apply)];

/// Counts distinct opponents dealt combat damage this turn via `game.combat_damaged_players`, pays that much life if
/// the controller can pay it, and draws that many cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut damaged_opps: Vec<Seat> = Vec::new();
    for &(_, seat) in &game.combat_damaged_players {
        if seat != you && !damaged_opps.contains(&seat) {
            damaged_opps.push(seat);
        }
    }
    let x = damaged_opps.len() as i32;
    if x == 0 {
        return Some(());
    }
    if game.player(you).life >= x {
        lose_life(game, you, x);
        draw(game, you, x as usize);
    }
    Some(())
}
