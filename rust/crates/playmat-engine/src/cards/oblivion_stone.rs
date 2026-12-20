//! Oblivion Stone: "{4}, {T}: Put a fate counter on target permanent. {5}, {T}, Sacrifice Oblivion Stone: Destroy each
//! nonland permanent without a fate counter on it, then remove all fate counters from all permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OblivionStone.OblivionStoneEffect", apply)];

/// Destroys each nonland permanent without a fate counter on it, then removes all fate counters from all permanents.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let perms: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for p in perms {
        if game.obj(p).zone != Zone::Battlefield || game.obj(p).phased_out {
            continue;
        }
        if !game.has_type(p, CardType::Land) && game.obj(p).counter("fate") <= 0 {
            destroy(game, p);
        }
    }
    let remaining: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for p in remaining {
        if game.obj(p).zone == Zone::Battlefield && !game.obj(p).phased_out {
            game.obj_mut(p).counters.retain(|(k, _)| k != "fate");
        }
    }
    Some(())
}
