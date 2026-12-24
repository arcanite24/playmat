//! Taunt: "During target player's next turn, creatures that player controls attack you if able."

use super::*;
use crate::state::{DelayedTrigger, ResolvedStatic};

const DELAYED: &str = "Taunt.TauntDelayedTriggeredAbility";
const APPLY: &str = "Taunt.TauntApplyEffect";
const REQ: &str = "Taunt.TauntRequirementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Taunt.TauntEffect", schedule),
    Handler::effect(APPLY, apply_req),
    Handler::trigger(
        DELAYED,
        "new BeginningOfUpkeepTriggeredAbility(TargetController.EACH_PLAYER, new InfoEffect(\"\"), false)",
        is_target_upkeep,
    ),
    Handler::requirement(
        REQ,
        applies,
        &[Require::MustAttack(always_true), Require::MustAttackPlayer(must_attack_you)],
    ),
];

fn schedule(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {"e": "step_begins", "step": "upkeep", "who": "any", "command": true},
        "check": DELAYED,
        "effects": [{"class": "CardEffect", "handler": APPLY}],
        "optional": false,
        "rule": "During that player's next turn, creatures they control attack you if able."
    }))
    .ok()?;
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Player(target_player)]],
        target_zcc: vec![vec![0]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

fn is_target_upkeep(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let target_player = item
        .from_delayed
        .and_then(|h| game.delayed_triggers.iter().find(|dt| dt.holder == h))
        .and_then(|dt| dt.targets.first().and_then(|ts| ts.first()).copied())
        .or_else(|| item.targets.first().and_then(|ts| ts.first()).copied());
    let Some(Target::Player(target_player)) = target_player else {
        return false;
    };
    game.active == Some(target_player)
}

fn apply_req(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target_player = cx
        .item
        .from_delayed
        .and_then(|h| game.delayed_triggers.iter().find(|dt| dt.holder == h))
        .and_then(|dt| dt.targets.first().and_then(|ts| ts.first()).copied())
        .or_else(|| cx.target(0));
    let Some(Target::Player(target_player)) = target_player else {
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
        until_turn_of: None,
        lasting: false,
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
