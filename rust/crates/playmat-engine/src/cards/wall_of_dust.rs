//! Wall of Dust: "Whenever Wall of Dust blocks a creature, that creature can't attack during its controller's next
//! turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_ATTACK: &str = "WallOfDust.CantAttackEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WallOfDust.WallOfDustRestrictionEffect", apply),
    Handler::restriction(CANT_ATTACK, cant_attack_applies, &[Restrict::CantAttack(is_owners_turn)]),
];

/// Stops the blocked creature from attacking during its controller's next turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let ctrl = game.obj(target).controller;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_ATTACK})).ok()?;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp: ts,
        targets: vec![(Target::Obj(target), zcc)],
        until_turn_of: Some(ctrl),
        lasting: false,
    });
    Some(())
}

fn cant_attack_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn is_owners_turn(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.active == Some(game.obj(id).controller)
}
