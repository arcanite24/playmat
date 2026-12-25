//! Taunt: "During target player's next turn, creatures that player controls attack you if able."

use super::*;
use crate::state::ResolvedStatic;

const REQ: &str = "Taunt.TauntRequirementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Taunt.TauntEffect", apply_req),
    Handler::requirement(
        REQ,
        applies,
        &[Require::MustAttack(always_true), Require::MustAttackPlayer(must_attack_you)],
    ),
];

fn apply_req(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": REQ
    }))
    .ok()?;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp: ts,
        targets: vec![(Target::Player(target_player), 0)],
        until_turn_of: Some(cx.controller()),
        lasting: true,
    });
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
        && cx.target_player(0) == Some(o.controller)
        && o.controller != cx.controller
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn must_attack_you(_game: &Game, cx: &StaticCx, _id: ObjId) -> Option<Seat> {
    Some(cx.controller)
}
