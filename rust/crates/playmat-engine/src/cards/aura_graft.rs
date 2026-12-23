//! Aura Graft: "Gain control of target Aura that's attached to a permanent. Attach it to another permanent it can
//! enchant."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("AuraGraft.AuraGraftAttachedToPermanentPredicate", attached_to_permanent),
    Handler::effect("AuraGraft.AuraGraftMoveAuraEffect", move_aura),
];

fn attached_to_permanent(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.attached(id).is_some_and(|a| game.obj(a).zone == Zone::Battlefield)
}

fn move_aura(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(aura) = cx.obj(0) else { return Some(()) };
    if game.obj(aura).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(prev) = game.attached(aura) else { return Some(()) };
    if game.obj(prev).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let Some(TargetDef::TargetPermanent { filter, .. }) = game.obj(aura).def.spell.targets.first().cloned() else {
        return Some(());
    };
    let objs: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            p != prev
                && !game.obj(p).phased_out
                && game.filter_matches(&filter, you, Some(aura), p)
                && !game.protected_from(p, aura)
        })
        .collect();
    if objs.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &objs, &objs, 1, 1, "attach")?;
    if let Some(&new_target) = chosen.first() {
        let zcc = game.obj(new_target).zcc;
        game.attach_to(aura, new_target, zcc);
    }
    Some(())
}
