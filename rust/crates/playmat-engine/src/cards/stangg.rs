//! Stangg: "When Stangg enters the battlefield, create Stangg Twin, a legendary 3/4 red and green Human Warrior creature
//! token. Exile that token when Stangg leaves the battlefield. Sacrifice Stangg when that token leaves the battlefield."

use super::*;
use crate::card::AbilityDef;
use crate::state::DelayedTrigger;

const STANGG_LEAVES: &str = "Stangg.StanggLeavesTriggeredAbility";
const TWIN_LEAVES: &str = "Stangg.StanggTwinLeavesTriggeredAbility";
const EXILE_TOKEN: &str = "Stangg.StanggExileTokenEffect";
const SAC_SOURCE: &str = "Stangg.StanggSacrificeSourceEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Stangg.StanggCreateTokenEffect", apply).tokens(&["StanggTwinToken"]),
    Handler::effect(EXILE_TOKEN, exile_token),
    Handler::effect(SAC_SOURCE, sacrifice_source),
    Handler::trigger(
        STANGG_LEAVES,
        "new LeavesBattlefieldAllTriggeredAbility(new ExileTargetEffect(), StaticFilters.FILTER_PERMANENT)",
        stangg_leaves_check,
    ),
    Handler::trigger(
        TWIN_LEAVES,
        "new LeavesBattlefieldAllTriggeredAbility(new SacrificeSourceEffect(), StaticFilters.FILTER_PERMANENT)",
        twin_leaves_check,
    ),
];

/// Creates the Stangg Twin token and registers delayed triggers linking Stangg and the token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let before_objs = game.objs.len();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if d.stopped() {
        return None;
    }
    let created: Vec<(ObjId, u32)> = (before_objs..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&id| game.obj(id).token)
        .map(|id| (id, game.obj(id).zcc))
        .collect();

    // Delayed trigger: exile the created token(s) when Stangg leaves the battlefield.
    let stangg_check: TriggerHandler = serde_json::from_value(serde_json::json!(STANGG_LEAVES)).ok()?;
    let exile_eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": EXILE_TOKEN})).ok()?;
    let mut target_objs = vec![Target::Obj(src)];
    let mut target_zccs = vec![src_zcc];
    for &(tok, tok_zcc) in &created {
        target_objs.push(Target::Obj(tok));
        target_zccs.push(tok_zcc);
    }
    let ability_a = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::default(), to_hand: false },
        effects: vec![exile_eff],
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
        check: Some(stangg_check),
        rule: "Exile that token when {this} leaves the battlefield.".into(),
    };
    let mut def_a = (*game.obj(src).def).clone();
    def_a.abilities = vec![ability_a];
    let holder_a = game.create_obj(Arc::new(def_a), you, Zone::Command);
    game.obj_mut(holder_a).trigger_order = (1 << 32) + holder_a.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder: holder_a,
        source: (src, src_zcc),
        targets: vec![target_objs],
        target_zcc: vec![target_zccs],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });

    // Delayed trigger: sacrifice Stangg when a created token leaves the battlefield.
    if !created.is_empty() {
        let twin_check: TriggerHandler = serde_json::from_value(serde_json::json!(TWIN_LEAVES)).ok()?;
        let sac_eff: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": SAC_SOURCE})).ok()?;
        let mut twin_objs = vec![Target::Obj(src)];
        let mut twin_zccs = vec![src_zcc];
        for &(tok, tok_zcc) in &created {
            twin_objs.push(Target::Obj(tok));
            twin_zccs.push(tok_zcc);
        }
        let ability_b = AbilityDef::TriggeredAbility {
            on: Trigger::LeavesAll { filter: Filter::default(), to_hand: false },
            effects: vec![sac_eff],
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
            check: Some(twin_check),
            rule: "Sacrifice {this} when that token leaves the battlefield.".into(),
        };
        let mut def_b = (*game.obj(src).def).clone();
        def_b.abilities = vec![ability_b];
        let holder_b = game.create_obj(Arc::new(def_b), you, Zone::Command);
        game.obj_mut(holder_b).trigger_order = (1 << 32) + holder_b.0 as u64;
        game.delayed_triggers.push(DelayedTrigger {
            holder: holder_b,
            source: (src, src_zcc),
            targets: vec![twin_objs],
            target_zcc: vec![twin_zccs],
            end_of_turn: false,
            until_end_of_next_turn: None,
            until_your_next_turn: None,
            once: created.len() <= 1,
        });
    }
    Some(())
}

/// Checks whether Stangg itself (with its saved zone-change count) is the permanent leaving the battlefield.
fn stangg_leaves_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(stangg)) = dt.targets.first().and_then(|ts| ts.first()).copied() else { return false };
    let Some(stangg_zcc) = dt.target_zcc.first().and_then(|zs| zs.first()).copied() else { return false };
    item.left == Some(stangg) && game.obj(stangg).zcc == stangg_zcc
}

/// Checks whether one of the created Stangg Twin tokens (with its saved zcc) is leaving the battlefield.
fn twin_leaves_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(ts) = dt.targets.first() else { return false };
    let Some(zs) = dt.target_zcc.first() else { return false };
    let Some(left) = item.left else { return false };
    for (t, z) in ts.iter().skip(1).zip(zs.iter().skip(1)) {
        if *t == Target::Obj(left) && game.obj(left).zcc == *z {
            return true;
        }
    }
    false
}

/// Exiles any tracked Stangg Twin token still on the battlefield with its saved zone-change count.
fn exile_token(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(holder) = cx.item.from_delayed else { return Some(()) };
    let tokens: Vec<(ObjId, u32)> = game
        .delayed_triggers
        .iter()
        .find(|d| d.holder == holder)
        .and_then(|dt| Some((dt.targets.first()?, dt.target_zcc.first()?)))
        .map(|(ts, zs)| {
            ts.iter()
                .skip(1)
                .zip(zs.iter().skip(1))
                .filter_map(|(t, z)| {
                    if let Target::Obj(id) = *t {
                        Some((id, *z))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    for (tok, tok_zcc) in tokens {
        if game.obj(tok).zone == Zone::Battlefield && game.obj(tok).zcc == tok_zcc {
            game.move_to(tok, Zone::Exile);
        }
    }
    Some(())
}

/// Sacrifices Stangg if it is still on the battlefield with its saved zone-change count.
fn sacrifice_source(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(holder) = cx.item.from_delayed else { return Some(()) };
    let Some((stangg, stangg_zcc)) = game.delayed_triggers.iter().find(|d| d.holder == holder).map(|dt| dt.source)
    else {
        return Some(());
    };
    if game.obj(stangg).zone == Zone::Battlefield && game.obj(stangg).zcc == stangg_zcc {
        sacrifice(game, stangg);
    }
    Some(())
}
