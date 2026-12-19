//! Path of Mettle // Metzali, Tower of Triumph:
//! Back face: "{2}{W}, {T}: Choose a creature at random that attacked this turn. Destroy that creature."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PathOfMettle.MetzaliTowerOfTriumphDestroyEffect", destroy_random_attacker)];

/// Picks one distinct permanent still on the battlefield that attacked this turn at random and destroys it.
fn destroy_random_attacker(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let mut candidates: Vec<ObjId> = Vec::new();
    for &(id, zcc) in &game.attacked_this_turn {
        let o = game.obj(id);
        if o.zone == Zone::Battlefield && o.zcc == zcc && !candidates.contains(&id) {
            candidates.push(id);
        }
    }
    if candidates.is_empty() {
        return Some(());
    }
    let idx = if candidates.len() < 2 { 0 } else { game.rng.next_int_bound(candidates.len() as i32) as usize };
    destroy_with(game, candidates[idx], true);
    Some(())
}
