//! Peace Talks: "This turn and next turn, creatures can't attack, and players and permanents can't be the targets of
//! spells or activated abilities."

use super::*;
use crate::state::ResolvedStatic;

const CANT_ATTACK: &str = "PeaceTalks.PeaceTalksCantAttackEffect";
const CANT_TARGET: &str = "PeaceTalks.PeaceTalksPlayersAndPermanentsCantBeTargetsOfSpellsOrActivatedAbilities";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PeaceTalks.PeaceTalksEffect", apply),
    Handler::restriction(CANT_ATTACK, cant_attack_applies, &[Restrict::CantAttack(always_true)]).lasting(),
    Handler::rule(CANT_TARGET, Rule::CantBeTargeted(cant_target)).lasting(),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let end_turn = game.turn + 1;
    let attack_effect: EffectDef =
        serde_json::from_value(serde_json::json!({
            "class": "CardStatic",
            "handler": CANT_ATTACK,
            "args": [end_turn.to_string()],
        }))
        .ok()?;
    let target_effect: EffectDef =
        serde_json::from_value(serde_json::json!({
            "class": "CardStatic",
            "handler": CANT_TARGET,
            "args": [end_turn.to_string()],
        }))
        .ok()?;
    let ts1 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: attack_effect,
        source: src,
        controller: you,
        timestamp: ts1,
        targets: Vec::new(),
        until_turn_of: None,
        lasting: true,
    });
    let ts2 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: target_effect,
        source: src,
        controller: you,
        timestamp: ts2,
        targets: Vec::new(),
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

fn active(game: &Game, cx: &StaticCx) -> bool {
    cx.arg_int(0).is_some_and(|end_turn| game.turn as i32 <= end_turn)
}

fn cant_attack_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    active(game, cx) && game.has_type(id, CardType::Creature)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn cant_target(game: &Game, cx: &StaticCx, _seat: Seat, _src: ObjId, _id: ObjId) -> bool {
    active(game, cx)
}
