//! Corrosion: "At the beginning of your upkeep, put a rust counter on each artifact target opponent controls. Then
//! destroy each artifact with mana value less than or equal to the number of rust counters on it. Artifacts destroyed
//! this way can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Corrosion.CorrosionUpkeepEffect", apply),
    Handler::effect("Corrosion.CorrosionRemoveCountersEffect", remove_rust),
];

/// Puts a rust counter on each artifact the target opponent controls, then destroys every artifact on the battlefield
/// with mana value less than or equal to its rust counters (no regeneration).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let battlefield = game.battlefield.iter().copied().collect::<Vec<_>>();
    if let Some(target_opp) = cx.player(0) {
        for &perm in &battlefield {
            if game.obj(perm).zone == Zone::Battlefield
                && game.obj(perm).controller == target_opp
                && game.has_type(perm, CardType::Artifact)
            {
                put_counters(game, perm, "rust", 1, you);
            }
        }
    }
    let to_check = game.battlefield.iter().copied().collect::<Vec<_>>();
    for perm in to_check {
        if game.obj(perm).zone == Zone::Battlefield
            && game.has_type(perm, CardType::Artifact)
            && game.obj(perm).def.mana_value() as i32 <= game.obj(perm).counter("rust")
        {
            destroy_with(game, perm, false);
        }
    }
    Some(())
}

/// Removes all rust counters from all permanents on the battlefield.
fn remove_rust(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let perms = game.battlefield.to_vec();
    for id in perms {
        game.obj_mut(id).counters.retain(|(n, _)| n != "rust");
    }
    Some(())
}
