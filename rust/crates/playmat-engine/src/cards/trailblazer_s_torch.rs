//! Trailblazer's Torch: "When Trailblazer's Torch enters the battlefield, you take the initiative. Whenever equipped
//! creature becomes blocked, it deals 2 damage to each creature blocking it. Equip {1}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TrailblazersTorch.TrailblazersTorchEffect", apply)];

/// The equipped attacking creature deals 2 damage to each creature blocking it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let attacker = cx.obj(0).or_else(|| {
        if cx.source_on_battlefield(game) {
            game.obj(cx.source_id()).attached_to.map(|(id, _)| id)
        } else {
            None
        }
    });
    let Some(attacker) = attacker else { return Some(()) };
    let azcc = game.obj(attacker).zcc;
    let mut blockers: Vec<ObjId> = Vec::new();
    for &((b, bz), (a, az)) in &game.watch.blocks {
        if a == attacker
            && az == azcc
            && game.obj(b).zone == Zone::Battlefield
            && game.obj(b).zcc == bz
            && !game.obj(b).phased_out
            && game.has_type(b, CardType::Creature)
            && !blockers.contains(&b)
        {
            blockers.push(b);
        }
    }
    if game.obj(attacker).zone == Zone::Battlefield {
        for &b in &game.obj(attacker).blocked_by {
            if game.obj(b).zone == Zone::Battlefield
                && !game.obj(b).phased_out
                && game.has_type(b, CardType::Creature)
                && !blockers.contains(&b)
            {
                blockers.push(b);
            }
        }
    }
    for blocker in blockers {
        deal_damage(game, attacker, Target::Obj(blocker), 2, false);
    }
    Some(())
}
