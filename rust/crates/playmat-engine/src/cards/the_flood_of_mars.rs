//! The Flood of Mars: "Islandwalk. Water Always Wins - Whenever The Flood of Mars attacks, put a flood counter on
//! another target creature or land. If it's a creature, it becomes a copy of The Flood of Mars. If it's a land, it
//! becomes an Island in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheFloodOfMars.TheFloodOfMarsEffect", apply)];

/// Puts a flood counter on the target permanent; if it is a creature it becomes a copy of the source, and if it is a
/// land it becomes an Island in addition to its other types.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    put_counters(game, target, "flood", 1, cx.controller());
    let is_creature = game.has_type(target, CardType::Creature);
    let is_land = game.has_type(target, CardType::Land);
    if is_creature {
        let copy = game.obj(cx.source.0).copiable();
        let old = game.obj(target).def.clone();
        for t in Arc::make_mut(&mut game.stack).iter_mut().chain(game.pending.iter_mut()) {
            if t.card == target && t.ability.is_some() && t.def.is_none() {
                t.def = Some(old.clone());
            }
        }
        let ob = game.obj_mut(target);
        ob.def = copy;
        ob.becomes_base = None;
        ob.until_end_of_turn_def = None;
        ob.eot_copy = None;
    }
    if is_land {
        let land_zcc = game.obj(target).zcc;
        game.land_becomes.push(crate::state::LandBecomes {
            land: target,
            land_zcc,
            source: None,
            until_eot: false,
            lose_other: false,
            land_types: vec!["Island".into()],
        });
        refresh_land_types(game);
    }
    Some(())
}
