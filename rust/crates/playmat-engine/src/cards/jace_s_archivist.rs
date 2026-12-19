//! Jace's Archivist: "{U}, {T}: Each player discards their hand, then draws cards equal to the greatest number of
//! cards a player discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JacesArchivist.JacesArchivistEffect", apply)];

/// In turn order starting with the controller, each player discards their hand; then each player draws cards equal to
/// the greatest number discarded by any player this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats: Vec<Seat> = (0..game.seats())
        .map(|i| (you + i) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    let mut max_discarded = 0usize;
    for &p in &seats {
        let hand_size = game.player(p).hand.len() as i32;
        if hand_size > 0 {
            let discarded = discard(game, d, p, hand_size);
            if d.stopped() {
                return None;
            }
            if discarded.len() > max_discarded {
                max_discarded = discarded.len();
            }
        }
    }
    if max_discarded > 0 {
        for &p in &seats {
            draw(game, p, max_discarded);
        }
    }
    Some(())
}
