//! Mandate of Abaddon: "Choose target creature you control. Destroy all creatures with power less than that
//! creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MandateOfAbaddon.MandateOfAbaddonEffect", apply)];

/// Destroys all creatures on the battlefield with power strictly less than the targeted creature's power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(creature).0;
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Creature) && game.power_toughness(o).0 < power)
        .collect();
    for p in targets {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    Some(())
}
