//! Occupation: "Creatures your opponents control enter the battlefield tapped. {W}{B}: Target creature can't attack
//! or block this turn, and its activated abilities can't be activated until end of turn."

use super::*;
use crate::state::ResolvedStatic;

const RESTRICT_COMBAT: &str = "Occupation.OccupationRestrictCombat";
const RESTRICT_ACTIVATE: &str = "Occupation.OccupationRestrictActivate";

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "Occupation.OccupationTapEffect",
        &[EventType::EntersBattlefield],
        tap_applies,
        tap_replace,
    ),
    Handler::effect("Occupation.OccupationOneShotEffect", apply_lock).args(&["text"]),
    Handler::restriction(
        RESTRICT_COMBAT,
        is_locked_target,
        &[Restrict::CantAttack(always_cant_attack), Restrict::CantBlock(always_cant_block)],
    ),
    Handler::rule(RESTRICT_ACTIVATE, Rule::CantUseActivatedAbilities(cant_use_abilities)),
];

fn tap_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.opponent(ev.player) && ev.target.is_some_and(|t| game.has_type(t, CardType::Creature))
}

fn tap_replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(t) = ev.target {
        game.obj_mut(t).tapped = true;
    }
    false
}

fn apply_lock(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let src = cx.source_id();
    let you = cx.controller();
    let combat_h: StaticHandler = serde_json::from_value(serde_json::json!(RESTRICT_COMBAT)).ok()?;
    let activate_h: StaticHandler = serde_json::from_value(serde_json::json!(RESTRICT_ACTIVATE)).ok()?;
    let combat_eff = EffectDef::CardStatic {
        handler: combat_h,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let activate_eff = EffectDef::CardStatic {
        handler: activate_h,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let ts1 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: combat_eff,
        source: src,
        controller: you,
        timestamp: ts1,
        targets: vec![(Target::Obj(target), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    let ts2 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: activate_eff,
        source: src,
        controller: you,
        timestamp: ts2,
        targets: vec![(Target::Obj(target), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn is_locked_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

fn always_cant_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn always_cant_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}

fn cant_use_abilities(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    is_locked_target(game, cx, id)
}
