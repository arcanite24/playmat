//! Infinite Reflection: "When this Aura enters attached to a creature, each other nontoken creature you control
//! becomes a copy of that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("InfiniteReflection.InfiniteReflectionTriggeredEffect", apply),
    Handler::replacement(
        "InfiniteReflection.InfiniteReflectionEntersBattlefieldEffect",
        &[EventType::EntersBattlefield],
        applies_nontoken_creature,
        replace_as_copy,
    ),
];

fn applies_nontoken_creature(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(target) = ev.target else { return false };
    let o = game.obj(target);
    !o.token && game.has_type(target, CardType::Creature) && game.attached(cx.source).is_some()
}

fn replace_as_copy(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = ev.target else { return false };
    let Some(from) = game.attached(cx.source) else { return false };
    if game.obj(from).zone != Zone::Battlefield {
        return false;
    }
    let copy_def = game.obj(from).copiable();
    let ob = game.obj_mut(target);
    if ob.printed_def.is_none() {
        ob.printed_def = Some(ob.def.clone());
    }
    ob.copied_def = Some(copy_def.clone());
    ob.def = copy_def;
    false
}

/// Makes each other nontoken creature the controller controls become a copy of the creature this Aura is attached to.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(to_copy_from) = game.attached(src) else {
        return Some(());
    };
    if game.obj(to_copy_from).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = cx.controller();
    let copy_def = game.obj(to_copy_from).copiable();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            p != to_copy_from
                && !game.obj(p).token
                && game.obj(p).controller == ctrl
                && game.has_type(p, CardType::Creature)
        })
        .collect();
    for p in targets {
        let old = game.obj(p).def.clone();
        for t in Arc::make_mut(&mut game.stack).iter_mut().chain(game.pending.iter_mut()) {
            if t.card == p && t.ability.is_some() && t.def.is_none() {
                t.def = Some(old.clone());
            }
        }
        let ob = game.obj_mut(p);
        if ob.printed_def.is_none() {
            ob.printed_def = Some(old);
        }
        ob.copied_def = Some(copy_def.clone());
        ob.def = copy_def.clone();
    }
    Some(())
}
