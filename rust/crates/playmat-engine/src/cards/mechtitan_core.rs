//! Mechtitan Core: "{5}, Exile Mechtitan Core and four other artifact creatures and/or Vehicles you control: Create
//! Mechtitan, a legendary 10/10 Construct artifact creature token with flying, vigilance, trample, lifelink, and haste
//! that's all colors. When that token leaves the battlefield, return all cards exiled with Mechtitan Core except
//! Mechtitan Core to the battlefield tapped under their owners' control."

use super::*;
use crate::card::{Filter, PutCards};
use crate::state::DelayedTrigger;

const DELAYED_TRIGGER: &str = "MechtitanCore.MechtitanCoreTriggeredAbility";
const RETURN_EFFECT: &str = "MechtitanCore.MechtitanCoreReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MechtitanCore.MechtitanCoreTokenEffect", apply).tokens(&["MechtitanToken"]),
    Handler::trigger(
        DELAYED_TRIGGER,
        "new LeavesBattlefieldAllTriggeredAbility(new MechtitanCoreReturnEffect(), StaticFilters.FILTER_PERMANENT)",
        token_left,
    ),
    Handler::effect(RETURN_EFFECT, return_exiled),
];

/// Creates the Mechtitan token and registers a delayed trigger watching for that token leaving the battlefield.
/// When it leaves, all non-token cards exiled with Mechtitan Core (excluding Mechtitan Core itself) return tapped
/// under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let you = cx.controller();
    let (src, zcc) = cx.source;

    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let added: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|id| !before.contains(id)).collect();
    if added.is_empty() {
        return Some(());
    }

    // Collect cards exiled as part of activating this ability (ExileTargetCost records src with its post-exile zcc).
    let exiled: Vec<(ObjId, u32)> = game
        .exiled_for_source
        .iter()
        .filter(|(s, z, c)| {
            *s == src
                && (*z == zcc || *z == zcc + 1 || *z + 1 == zcc)
                && *c != src
                && game.obj(*c).zone == Zone::Exile
                && !game.obj(*c).token
        })
        .map(|(_, _, c)| (*c, game.obj(*c).zcc))
        .collect();

    let return_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_EFFECT})).ok()?;
    let check_handler = serde_json::from_value(serde_json::json!(DELAYED_TRIGGER)).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::of(vec![]), to_hand: false },
        effects: vec![return_effect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: Some(check_handler),
        rule: "When that token leaves the battlefield, return all cards exiled with {this} except {this} to the battlefield tapped under their owners' control".into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;

    let token_targets: Vec<Target> = added.iter().map(|&id| Target::Obj(id)).collect();
    let token_zccs: Vec<u32> = added.iter().map(|&id| game.obj(id).zcc).collect();
    let exiled_targets: Vec<Target> = exiled.iter().map(|&(id, _)| Target::Obj(id)).collect();
    let exiled_zccs: Vec<u32> = exiled.iter().map(|&(_, z)| z).collect();

    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![token_targets, exiled_targets],
        target_zcc: vec![token_zccs, exiled_zccs],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}

/// Checks whether the permanent that left the battlefield is one of the tracked Mechtitan tokens.
fn token_left(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(left) = item.left else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == h) else { return false };
    let (Some(ts), Some(zs)) = (dt.targets.first(), dt.target_zcc.first()) else { return false };
    let cur_zcc = game.obj(left).zcc;
    ts.iter().zip(zs.iter()).any(|(t, z)| *t == Target::Obj(left) && (cur_zcc == *z || cur_zcc == *z + 1))
}

/// Returns all tracked exiled cards that are still in exile to the battlefield tapped under their owners' control.
fn return_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(h) = cx.item.from_delayed else { return Some(()) };
    let mut to_return: Vec<(ObjId, Seat)> = Vec::new();
    let mut remove_holder = false;
    let mut exiled_pairs: Vec<(ObjId, u32)> = Vec::new();
    if let Some(dt) = game.delayed_triggers.iter_mut().find(|dt| dt.holder == h) {
        if let Some(left) = cx.item.left {
            if let (Some(ts), Some(zs)) = (dt.targets.first_mut(), dt.target_zcc.first_mut()) {
                if let Some(pos) = ts.iter().position(|t| *t == Target::Obj(left)) {
                    ts.remove(pos);
                    if pos < zs.len() {
                        zs.remove(pos);
                    }
                }
                remove_holder = ts.is_empty();
            }
        }
        if let (Some(es), Some(ezs)) = (dt.targets.get(1), dt.target_zcc.get(1)) {
            for (t, z) in es.iter().zip(ezs.iter()) {
                if let Target::Obj(c) = *t {
                    exiled_pairs.push((c, *z));
                }
            }
        }
    }
    for (c, z) in exiled_pairs {
        if game.obj(c).zone == Zone::Exile && !game.obj(c).token && game.obj(c).zcc == z {
            to_return.push((c, game.obj(c).owner));
        }
    }
    if remove_holder {
        game.delayed_triggers.retain(|dt| dt.holder != h);
    }
    for (c, owner) in to_return {
        if game.obj(c).zone == Zone::Exile
            && !game.obj(c).token
            && !put_cards(game, d, owner, &[c], PutCards::BattlefieldTapped)
        {
            return None;
        }
    }
    Some(())
}
