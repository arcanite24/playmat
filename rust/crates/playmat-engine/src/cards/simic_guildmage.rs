//! Simic Guildmage: "{1}{G}: Move a +1/+1 counter from target creature onto another target creature with the same
//! controller. {1}{U}: Attach target Aura enchanting a permanent to another permanent with the same controller."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("SimicGuildmage.SameControllerPredicate", same_controller),
    Handler::effect("SimicGuildmage.MoveAuraEffect", move_aura),
];

fn same_controller(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Obj(first)) = game.chosen_before.first().copied() else {
        return true;
    };
    if game.obj(first).zone != Zone::Battlefield || game.obj(id).zone != Zone::Battlefield {
        return true;
    }
    game.obj(first).controller == game.obj(id).controller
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
    let prev_ctrl = game.obj(prev).controller;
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
                && game.obj(p).controller == prev_ctrl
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
