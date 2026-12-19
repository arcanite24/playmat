//! Capricious Efreet: "At the beginning of your upkeep, choose target nonland permanent you control and up to two
//! target nonland permanents you don't control. Destroy one of them at random."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CapriciousEfreet.CapriciousEfreetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut targets = Vec::new();
    if let Some(p) = cx.obj(0) {
        if game.obj(p).zone == Zone::Battlefield {
            targets.push(p);
        }
    }
    for p in cx.objs(1) {
        if game.obj(p).zone == Zone::Battlefield {
            targets.push(p);
        }
    }
    if !targets.is_empty() {
        let pick = targets[game.rng.next_int_bound(targets.len() as i32) as usize];
        destroy(game, pick);
    }
    Some(())
}
