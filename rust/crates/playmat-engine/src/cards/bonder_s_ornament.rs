//! Bonder's Ornament: "{4}, {T}: Each player who controls a permanent named Bonder's Ornament draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BondersOrnament.BondersOrnamentEffect", apply)];

/// In turn order starting with the controller, each living player who controls a permanent named Bonder's Ornament
/// draws a card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut seats = Vec::new();
    let mut cur = cx.controller();
    for _ in 0..game.seats() {
        if !game.player(cur).lost && !seats.contains(&cur) {
            seats.push(cur);
        }
        cur = game.next_living_seat(cur);
    }
    for seat in seats {
        let controls_ornament = game.battlefield.iter().any(|p| {
            let o = game.obj(*p);
            o.controller == seat && !o.phased_out && o.name() == "Bonder's Ornament"
        });
        if controls_ornament {
            draw(game, seat, 1);
        }
    }
    Some(())
}
