//! Sizzling Soloist: "Alliance - Whenever another creature you control enters, target creature an opponent controls
//! can't block this turn. If this is the second time this ability has resolved this turn, that creature attacks during
//! its controller's next combat phase if able."

use super::*;
use crate::state::{DelayedTrigger, ResolvedStatic};

const DELAYED: &str = "SizzlingSoloist.SizzlingSoloistDelayedTrigger";
const APPLY: &str = "SizzlingSoloist.SizzlingSoloistApplyEffect";
const REQ: &str = "SizzlingSoloist.SizzlingSoloistRequirementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SizzlingSoloist.SizzlingSoloistEffect", schedule),
    Handler::effect(APPLY, apply_req),
    Handler::trigger(
        DELAYED,
        "new BeginningOfCombatTriggeredAbility(TargetController.ANY, new InfoEffect(\"\"), false)",
        is_target_controller_combat,
    ),
    Handler::requirement(REQ, applies, &[Require::MustAttack(always_true)]),
];

fn schedule(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let o = game.obj(target);
    if o.zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = o.zcc;
    let you = cx.controller();
    let src = cx.source_id();
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {"e": "step_begins", "step": "combat", "who": "any", "command": true},
        "check": DELAYED,
        "effects": [{"class": "CardEffect", "handler": APPLY}],
        "optional": false,
        "rule": "That creature attacks during its controller's next combat phase if able."
    }))
    .ok()?;
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Obj(target)]],
        target_zcc: vec![vec![zcc]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

fn is_target_controller_combat(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let dt = item.from_delayed.and_then(|h| game.delayed_triggers.iter().find(|dt| dt.holder == h));
    let (Some(Target::Obj(tgt)), Some(zcc)) = (
        dt.and_then(|d| d.targets.first().and_then(|ts| ts.first()).copied())
            .or_else(|| item.targets.first().and_then(|ts| ts.first()).copied()),
        dt.and_then(|d| d.target_zcc.first().and_then(|zs| zs.first()).copied())
            .or_else(|| item.target_zcc.first().and_then(|zs| zs.first()).copied()),
    ) else {
        return false;
    };
    let o = game.obj(tgt);
    o.zone == Zone::Battlefield && o.zcc == zcc && game.active == Some(o.controller)
}

fn apply_req(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let zcc = cx
        .item
        .target_zcc
        .first()
        .and_then(|zs| zs.first())
        .copied()
        .unwrap_or_else(|| game.obj(target).zcc);
    let o = game.obj(target);
    if o.zone != Zone::Battlefield || o.zcc != zcc {
        return Some(());
    }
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
        targets: vec![(Target::Obj(target), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
