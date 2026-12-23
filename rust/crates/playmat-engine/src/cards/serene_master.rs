//! Serene Master: "Whenever Serene Master blocks, exchange its power and the power of target creature it's blocking
//! until end of combat."

use super::*;
use crate::state::ResolvedStatic;

const SET_POWER: &str = "SereneMaster.SereneMasterSetPowerEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SereneMaster.SereneMasterEffect", apply),
    Handler::continuous(SET_POWER, affects, Layer::SetPower(set_power)),
];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if matches!(game.step, Some(Step::PostcombatMain | Step::EndTurn | Step::Cleanup)) {
        return false;
    }
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn set_power(_game: &Game, cx: &StaticCx, _id: ObjId) -> i32 {
    cx.arg_int(0).unwrap_or(0)
}

fn push_set_power(game: &mut Game, source: ObjId, controller: Seat, target: ObjId, power: i32) {
    let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(SET_POWER)) else {
        return;
    };
    let zcc = game.obj(target).zcc;
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![power.to_string()],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source,
        controller,
        timestamp: ts,
        targets: vec![(Target::Obj(target), zcc)],
        until_turn_of: None,
        lasting: false,
    });
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else {
        return Some(());
    };
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) || game.obj(attacker).zone != Zone::Battlefield {
        return Some(());
    }
    let src_power = game.power_toughness(src).0;
    let atk_power = game.power_toughness(attacker).0;
    push_set_power(game, src, cx.controller(), src, atk_power);
    push_set_power(game, src, cx.controller(), attacker, src_power);
    Some(())
}
