//! Cold Storage: "{3}: Exile target creature you control. Sacrifice Cold Storage: Return each creature card exiled
//! with Cold Storage to the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ColdStorage.ColdStorageEffect", apply)];

/// Returns each card still in this source's exile zone to the battlefield under the ability's controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let mut exiled: Vec<ObjId> = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src && (z == zcc || z + 1 == zcc) && game.obj(c).zone == Zone::Exile && !exiled.contains(&c) {
            exiled.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc)) && !exiled.contains(&c)
        {
            exiled.push(c);
        }
    }
    if !exiled.is_empty() && !put_cards(game, d, cx.controller(), &exiled, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
