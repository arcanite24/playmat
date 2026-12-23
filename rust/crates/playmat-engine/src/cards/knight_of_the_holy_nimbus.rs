//! Knight of the Holy Nimbus: "Flanking. If Knight of the Holy Nimbus would be destroyed, regenerate it.
//! {2}: Knight of the Holy Nimbus can't be regenerated this turn. Only any opponent may activate this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "KnightOfTheHolyNimbus.KnightOfTheHolyNimbusReplacementEffect",
    &[EventType::DestroyPermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && game.obj(cx.source).zone == Zone::Battlefield
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let id = cx.source;
    if ev.amount != 0 || game.obj(id).zone != Zone::Battlefield {
        return false;
    }
    let zcc = game.obj(id).zcc;
    if game
        .eot_effects
        .iter()
        .any(|(e, _, _)| matches!(e, EffectDef::CantRegenerateTargetEffect { target: Some(t) } if *t == (id, zcc)))
        || cant_regenerate(game, id)
    {
        return false;
    }
    if any_replacement(game, EventType::Regenerate) {
        let mut rev = Event {
            target: Some(id),
            ..Event::new(EventType::Regenerate, game.obj(id).controller)
        };
        if replace_event(game, &mut rev, 0) {
            return false;
        }
    }
    tap(game, id);
    let (attacking, blocking) = {
        let o = game.obj_mut(id);
        o.damage = 0;
        o.deathtouched = false;
        let a = o.attacking.take().is_some();
        o.attacking_pw = None;
        o.blocked = false;
        o.blocks = 0;
        (a, std::mem::take(&mut o.blocking))
    };
    let blockers = std::mem::take(&mut game.obj_mut(id).blocked_by);
    if attacking {
        for b in blockers {
            game.obj_mut(b).blocking.retain(|x| *x != id);
        }
    }
    for a in blocking {
        game.obj_mut(a).blocked_by.retain(|x| *x != id);
    }
    true
}
