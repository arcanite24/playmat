//! Mirror of Life Trapping: "Whenever a creature enters, if it was cast, exile it, then return all other permanent
//! cards exiled with Mirror of Life Trapping to the battlefield under their owners' control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MirrorOfLifeTrapping.MirrorOfLifeTrappingEffect", apply),
    Handler::predicate("MirrorOfLifeTrapping.MirrorOfLifeTrappingCastPredicate", was_cast),
];

fn was_cast(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.cast
}

/// Snapshots permanent cards previously exiled with this source, exiles the entering creature into this source's exile
/// zone, then returns the previously exiled permanent cards under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let zone = cx.source;
    let to_return: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.zone == Zone::Exile && !o.token && o.exiled_with == Some(zone)
        })
        .collect();
    if let Some(perm) = cx.obj(0) {
        if game.obj(perm).zone == Zone::Battlefield {
            game.move_to(perm, Zone::Exile);
            if game.obj(perm).zone == Zone::Exile && !game.obj(perm).token {
                game.obj_mut(perm).exiled_with = Some(zone);
            }
        }
    }
    for c in to_return {
        let o = game.obj(c);
        let is_permanent_card = o.def.types.iter().any(|t| {
            matches!(
                t,
                CardType::Artifact
                    | CardType::Battle
                    | CardType::Creature
                    | CardType::Enchantment
                    | CardType::Land
                    | CardType::Planeswalker
            )
        });
        if o.zone == Zone::Exile && !o.token && is_permanent_card {
            let owner = o.owner;
            enter_battlefield(game, d, c, owner, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
