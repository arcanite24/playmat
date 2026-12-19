//! Hellish Rebuke: "Until end of turn, permanents your opponents control gain 'When this permanent deals damage to
//! the player who cast Hellish Rebuke, sacrifice this permanent. You lose 2 life.'"

use super::*;
use crate::card::AbilityDef;
use crate::state::DelayedTrigger;

const DELAYED: &str = "HellishRebuke.HellishRebukeTriggeredAbility";
const SACRIFICE: &str = "HellishRebuke.HellishRebukeSacrificeEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HellishRebuke.HellishRebukeEffect", apply),
    Handler::effect(SACRIFICE, sacrifice_and_lose),
    Handler::trigger(DELAYED, "new DamagedPlayerTriggeredAbility(new SacrificeSourceEffect())", delayed_check),
];

/// Registers a delayed trigger until end of turn for each permanent an opponent controls at resolution: when it
/// deals damage to the player who cast Hellish Rebuke, sacrifice it and its controller loses 2 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let caster = game
        .watch
        .spells
        .iter()
        .rev()
        .find(|s| s.card == cx.source_id())
        .map(|s| s.caster)
        .unwrap_or(you);
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let sac_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": SACRIFICE})).ok()?;
    let source_name = game.obj(cx.source_id()).name().to_string();
    let perms: Vec<(ObjId, u32, Seat)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller != you && !game.obj(p).phased_out)
        .map(|p| {
            let o = game.obj(p);
            (p, o.zcc, o.controller)
        })
        .collect();
    for (perm, zcc, ctrl) in perms {
        let ability = AbilityDef::TriggeredAbility {
            on: Trigger::DamagedPlayer,
            effects: vec![sac_effect.clone()],
            targets: Vec::new(),
            optional: false,
            condition: None,
            trigger_condition: None,
            set_target_pointer: false,
            set_target_pointer_player: true,
            limit_per_turn: None,
            once_each_turn: false,
            modes: Vec::new(),
            mode_count: None,
            that_player_controls: false,
            that_player_name: None,
            that_player_owned: false,
            check: Some(check),
            rule: format!(
                "When this permanent deals damage to the player who cast {source_name}, sacrifice this permanent. \
                 You lose 2 life."
            ),
        };
        let mut def = (*game.obj(perm).def).clone();
        def.abilities = vec![ability];
        let holder = game.create_obj(Arc::new(def), ctrl, Zone::Command);
        game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
        game.delayed_triggers.push(DelayedTrigger {
            holder,
            source: (perm, zcc),
            targets: vec![vec![Target::Obj(perm), Target::Player(caster)]],
            target_zcc: vec![vec![zcc, 0]],
            end_of_turn: true,
            until_end_of_next_turn: None,
            until_your_next_turn: None,
            once: false,
        });
    }
    Some(())
}

/// Checks that the tracked permanent dealt damage to the player who cast Hellish Rebuke.
fn delayed_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(perm)) = dt.targets.first().and_then(|ts| ts.first()).copied() else { return false };
    let Some(perm_zcc) = dt.target_zcc.first().and_then(|zs| zs.first()).copied() else { return false };
    let Some(Target::Player(caster)) = dt.targets.first().and_then(|ts| ts.get(1)).copied() else { return false };
    let Some(Target::Player(damaged)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    item.entering == Some(perm)
        && game.obj(perm).zone == Zone::Battlefield
        && game.obj(perm).zcc == perm_zcc
        && damaged == caster
}

/// Sacrifices the tracked permanent if it is still on the battlefield and makes its controller lose 2 life.
fn sacrifice_and_lose(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(holder) = cx.item.from_delayed else { return Some(()) };
    let Some((perm, perm_zcc)) = game.delayed_triggers.iter().find(|d| d.holder == holder).and_then(|dt| {
        let p = match dt.targets.first().and_then(|ts| ts.first()) {
            Some(Target::Obj(id)) => *id,
            _ => return None,
        };
        let z = dt.target_zcc.first().and_then(|zs| zs.first()).copied()?;
        Some((p, z))
    }) else {
        return Some(());
    };
    let ctrl = game.obj(perm).controller;
    if game.obj(perm).zone == Zone::Battlefield && game.obj(perm).zcc == perm_zcc {
        sacrifice(game, perm);
    }
    lose_life(game, ctrl, 2);
    Some(())
}
