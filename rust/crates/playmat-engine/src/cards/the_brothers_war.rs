//! The Brothers' War: "I -- Create two tapped Powerstone tokens. II -- Choose two target players. Until your next
//! turn, each creature they control attacks the other chosen player each combat if able. III -- The Brothers' War deals
//! X damage to any target and X damage to any other target, where X is the number of artifacts you control."

use super::*;
use crate::state::ResolvedStatic;

const REQ: &str = "TheBrothersWar.TheBrothersWarRequirementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheBrothersWar.TheBrothersWarEffect", apply),
    Handler::requirement(
        REQ,
        applies,
        &[Require::MustAttack(always_true), Require::MustAttackPlayer(must_attack_other)],
    ),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let players: Vec<Seat> = cx
        .legal
        .first()
        .into_iter()
        .flatten()
        .filter_map(|t| if let Target::Player(p) = *t { Some(p) } else { None })
        .collect();
    if players.len() != 2 {
        return Some(());
    }
    let (p0, p1) = (players[0], players[1]);
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": REQ
    }))
    .ok()?;
    let you = cx.controller();
    let src = cx.source_id();
    for (atk, def_p) in [(p0, p1), (p1, p0)] {
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: effect.clone(),
            source: src,
            controller: you,
            timestamp: ts,
            targets: vec![(Target::Player(atk), 0), (Target::Player(def_p), 0)],
            until_turn_of: Some(you),
            lasting: false,
        });
    }
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
        && cx.target_player(0) == Some(o.controller)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn must_attack_other(_game: &Game, cx: &StaticCx, _id: ObjId) -> Option<Seat> {
    cx.target_player(1)
}
