//! Seeds of Innocence: "Destroy all artifacts. They can't be regenerated. The controller of each of those artifacts
//! gains life equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SeedsOfInnocence.SeedsOfInnocenceEffect", apply)];

/// Destroys each artifact without regeneration; for each artifact destroyed, its controller gains life equal to its
/// mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Artifact))
        .collect();
    for id in artifacts {
        if game.obj(id).zone != Zone::Battlefield {
            continue;
        }
        let controller = game.obj(id).controller;
        let mv = game.obj(id).def.mana_value() as i32;
        let zcc = game.obj(id).zcc;
        destroy_with(game, id, false);
        if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != zcc {
            gain_life(game, controller, mv);
        }
    }
    Some(())
}
