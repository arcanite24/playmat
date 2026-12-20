//! Deadly Tempest: "Destroy all creatures. Each player loses life equal to the number of creatures they controlled that
//! were destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeadlyTempest.DeadlyTempestEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut counts = vec![0i32; game.seats()];
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).zone != Zone::Battlefield || game.obj(p).phased_out || !game.has_type(p, CardType::Creature) {
            continue;
        }
        let ctrl = game.obj(p).controller;
        destroy_with(game, p, true);
        if game.obj(p).zone != Zone::Battlefield {
            counts[ctrl] += 1;
        }
    }
    let mut seat = cx.controller();
    for _ in 0..game.seats() {
        let count = counts[seat];
        if count > 0 && !game.player(seat).lost {
            lose_life_by(game, seat, count, Some(cx.source_id()), false);
        }
        seat = (seat + 1) % game.seats();
    }
    Some(())
}
