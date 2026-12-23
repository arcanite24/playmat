//! Rowan Kenrith: "+2: During target player's next turn, each creature that player controls attacks if able. -2:
//! Rowan Kenrith deals 3 damage to each tapped creature target player controls."

use super::*;
use crate::state::ResolvedStatic;

const MUST_ATTACK: &str = "RowanKenrith.MustAttackNextTurn";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RowanKenrith.RowanKenrithAttackEffect", apply_attack),
    Handler::requirement(MUST_ATTACK, must_attack_applies, &[Require::MustAttack(always_true)]),
    Handler::effect("RowanKenrith.RowanKenrithDamageEffect", apply_damage),
];

fn apply_attack(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": MUST_ATTACK})).ok()?;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp: ts,
        targets: vec![(Target::Player(target_player), 0)],
        until_turn_of: Some(target_player),
        lasting: false,
    });
    Some(())
}

fn must_attack_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(p) = cx.target_player(0) else { return false };
    game.active == Some(p)
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == p
        && game.has_type(id, CardType::Creature)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn apply_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let victims: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == target_player && game.obj(id).tapped && game.has_type(id, CardType::Creature)
        })
        .collect();
    for v in victims {
        if game.obj(v).zone == Zone::Battlefield {
            deal_damage(game, src, Target::Obj(v), 3, false);
        }
    }
    Some(())
}
