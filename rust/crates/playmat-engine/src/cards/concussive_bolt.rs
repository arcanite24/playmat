//! Concussive Bolt: "Concussive Bolt deals 4 damage to target player or planeswalker. Metalcraft - If you control
//! three or more artifacts, creatures controlled by that player or by that planeswalker's controller can't block this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ConcussiveBolt.ConcussiveBoltEffect", set_metalcraft),
    Handler::restriction(
        "ConcussiveBolt.ConcussiveBoltRestrictionEffect",
        applies,
        &[Restrict::CantBlock(always_true)],
    ),
];

fn set_metalcraft(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Artifact))
        .count();
    let val = i32::from(artifacts >= 3);
    game.watch.card_watch.push(("concussive_bolt_metalcraft".to_string(), cx.source_id(), val));
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let metalcraft = game
        .watch
        .card_watch
        .iter()
        .rfind(|(k, src, _)| k == "concussive_bolt_metalcraft" && *src == cx.source)
        .is_some_and(|(_, _, v)| *v != 0);
    if !metalcraft || game.obj(id).zone != Zone::Battlefield {
        return false;
    }
    let Some(target_player) = cx.targets.first().and_then(|(t, zcc)| match *t {
        Target::Player(p) => Some(p),
        Target::Obj(o) if game.obj(o).zcc == *zcc => Some(game.obj(o).controller),
        _ => None,
    }) else {
        return false;
    };
    game.obj(id).controller == target_player
}

fn always_true(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
