//! Oriss, Samite Guardian: "Grandeur - Discard another card named Oriss, Samite Guardian: Target player can't cast
//! spells this turn, and creatures that player controls can't attack this turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_CAST: &str = "OrissSamiteGuardian.OrissSamiteGuardianCantCastEffect";
const CANT_ATTACK: &str = "OrissSamiteGuardian.OrissSamiteGuardianCantAttackEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OrissSamiteGuardian.OrissSamiteGuardianEffect", apply),
    Handler::rule(CANT_CAST, Rule::CantCast(cant_cast)),
    Handler::restriction(CANT_ATTACK, cant_attack_applies, &[Restrict::CantAttack(always_true)]),
];

/// Stops the targeted player from casting spells this turn and stops creatures they control from attacking this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let cast_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_CAST})).ok()?;
    let attack_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_ATTACK})).ok()?;
    let ts1 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: cast_effect,
        source: src,
        controller: you,
        timestamp: ts1,
        targets: vec![(Target::Player(target), 0)],
        until_turn_of: None,
        lasting: false,
    });
    let ts2 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: attack_effect,
        source: src,
        controller: you,
        timestamp: ts2,
        targets: vec![(Target::Player(target), 0)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    cx.target_player(0) == Some(seat)
}

fn cant_attack_applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    cx.target_player(0) == Some(game.obj(attacker).controller) && game.has_type(attacker, CardType::Creature)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
