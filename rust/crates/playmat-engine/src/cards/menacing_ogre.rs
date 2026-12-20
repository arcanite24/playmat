//! Menacing Ogre: "Trample, haste. When Menacing Ogre enters, each player secretly chooses a number. Then those
//! numbers are revealed. Each player with the highest number loses that much life. If you are one of those players,
//! put two +1/+1 counters on Menacing Ogre."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MenacingOgre.MenacingOgreEffect", apply)];

/// Each player in turn order starting with the controller chooses a number from 0 to 1000. Reveals the choices; each
/// player tied for highest loses that much life, and if the controller is among them, puts two +1/+1 counters on
/// Menacing Ogre.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut chosen: Vec<(Seat, i32)> = Vec::with_capacity(seats);
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let n = loop {
            match ask(game, d, p, &Query::Amount { min: 0, max: 1000 }) {
                Answer::Int(v) if (0..=1000).contains(&v) => break v,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        chosen.push((p, n));
    }
    let highest = chosen.iter().map(|(_, n)| *n).max().unwrap_or(0);
    for &(p, n) in &chosen {
        if log::kept(game) {
            log::inform(game, format!("{} chose number {}", log::player(p), n));
        }
        if n >= highest {
            lose_life(game, p, highest);
            if p == you && cx.source_on_battlefield(game) {
                add_counters_by(game, cx.source_id(), "+1/+1", 2, Some(you));
            }
        }
    }
    Some(())
}
