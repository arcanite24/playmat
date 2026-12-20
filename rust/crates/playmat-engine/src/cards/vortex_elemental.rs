//! Vortex Elemental: "{U}: Put Vortex Elemental and each creature blocking or blocked by it on top of their owners'
//! libraries, then those players shuffle their libraries. {3}{U}{U}: Target creature blocks Vortex Elemental this
//! turn if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VortexElemental.VortexElementalEffect", apply)];

/// Puts this permanent and each creature blocking or blocked by it on top of their owners' libraries, then shuffles.
/// Mirrors `VortexElemental.java`, which collects each permanent's controller into `playersToShuffle`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let mut creatures = vec![src];
    if cx.source_on_battlefield(game) {
        let o = game.obj(src);
        if o.attacking.is_some() {
            for &b in &o.blocked_by {
                if game.obj(b).zone == Zone::Battlefield && !creatures.contains(&b) {
                    creatures.push(b);
                }
            }
        } else if !o.blocking.is_empty() {
            for &a in &o.blocking {
                if game.obj(a).zone == Zone::Battlefield && !creatures.contains(&a) {
                    creatures.push(a);
                }
            }
        }
    }
    let mut players_to_shuffle = Vec::new();
    for &c in &creatures {
        if game.obj(c).zone == Zone::Battlefield {
            let p = game.obj(c).controller;
            if !players_to_shuffle.contains(&p) {
                players_to_shuffle.push(p);
            }
        }
    }
    for c in creatures {
        to_library(game, c, true);
    }
    for p in players_to_shuffle {
        cx.run_as(game, d, &[EffectDef::ShuffleLibrarySourceEffect], p);
    }
    Some(())
}
