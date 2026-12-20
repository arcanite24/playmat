//! Coward // Killer: "Killer deals 3 damage to target creature and each other creature that shares a creature type
//! with it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CowardKiller.KillerEffect", apply)];

/// Deals 3 damage to the target creature and to each other creature sharing a creature type with it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    deal_damage(game, src, Target::Obj(target), 3, false);
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            p != target
                && !game.obj(p).phased_out
                && game.has_type(p, CardType::Creature)
                && super::invasion_of_new_capenna::share_creature_types(game, target, p)
        })
        .collect();
    for p in others {
        deal_damage(game, src, Target::Obj(p), 3, false);
    }
    Some(())
}
