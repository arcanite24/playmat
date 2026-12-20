//! Bane of Progress: "When Bane of Progress enters, destroy all artifacts and enchantments. Put a +1/+1 counter on
//! Bane of Progress for each permanent destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BaneOfProgress.BaneOfProgressEffect", apply)];

/// Destroys all active artifacts and enchantments (regeneration allowed), then puts a +1/+1 counter on this permanent
/// for each one destroyed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let targets: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && (game.has_type(id, CardType::Artifact) || game.has_type(id, CardType::Enchantment))
        })
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    let mut destroyed = 0;
    for (id, zcc) in targets {
        let obj = game.obj(id);
        if obj.zone == Zone::Battlefield && obj.zcc == zcc {
            destroy(game, id);
            let after = game.obj(id);
            if after.zone != Zone::Battlefield || after.zcc != zcc {
                destroyed += 1;
            }
        }
    }
    if destroyed > 0 && cx.source_on_battlefield(game) {
        put_counters(game, cx.source_id(), "+1/+1", destroyed, cx.controller());
    }
    Some(())
}
