//! Whirlpool Warrior: "{R}, Sacrifice Whirlpool Warrior: Each player shuffles the cards from their hand into their
//! library, then draws that many cards."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WhirlpoolWarrior.WhirlpoolWarriorActivatedEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut counts = Vec::with_capacity(seats);
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let hand = std::mem::take(&mut game.player_mut(p).hand);
        let n = hand.len();
        if n > 0 {
            for c in hand {
                game.move_to(c, Zone::Library);
            }
            let mut lib = std::mem::take(&mut game.player_mut(p).library);
            game.rng.shuffle(&mut lib);
            game.player_mut(p).library = lib;
        }
        counts.push((p, n));
    }
    for (p, n) in counts {
        if n > 0 {
            draw_applied(game, p, n, &[]);
        }
    }
    Some(())
}
