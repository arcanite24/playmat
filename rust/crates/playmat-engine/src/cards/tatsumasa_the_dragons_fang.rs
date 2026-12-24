//! Tatsumasa, the Dragon's Fang: "Equipped creature gets +5/+5. {6}, Exile Tatsumasa, the Dragon's Fang: Create a
//! 5/5 blue Dragon Spirit creature token with flying. Return Tatsumasa to the battlefield under its owner's control
//! when that token dies. Equip {3}."

use super::*;
use crate::state::DelayedTrigger;

const DELAYED: &str = "TatsumasaTheDragonsFang.TatsumaTheDragonsFangTriggeredAbility";
const RETURN: &str = "TatsumasaTheDragonsFang.TatsumaReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TatsumasaTheDragonsFang.TatsumaTheDragonsFangEffect", apply)
        .tokens(&["TatsumaDragonToken"]),
    Handler::effect(RETURN, return_source),
    Handler::trigger(
        DELAYED,
        "new DiesCreatureTriggeredAbility(new ReturnToBattlefieldUnderOwnerControlTargetEffect(), false, StaticFilters.FILTER_PERMANENT)",
        is_tracked_token,
    ),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_in_exile = game.obj(src).zone == Zone::Exile;
    let src_exile_zcc = game.obj(src).zcc;

    let before = game.objs.len();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if d.stopped() {
        return None;
    }
    if !src_in_exile {
        return Some(());
    }

    let created: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&id| game.obj(id).token && game.obj(id).zone == Zone::Battlefield)
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    if created.is_empty() {
        return Some(());
    }

    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {"e": "dies_all", "filter": [], "include_self": true},
        "check": DELAYED,
        "effects": [{"class": "CardEffect", "handler": RETURN}],
        "optional": false,
        "rule": "Return {this} to the battlefield under its owner's control when that token dies."
    }))
    .ok()?;
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;

    let tok_targets: Vec<Target> = created.iter().map(|(id, _)| Target::Obj(*id)).collect();
    let tok_zccs: Vec<u32> = created.iter().map(|(_, z)| *z).collect();

    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![tok_targets, vec![Target::Obj(src)]],
        target_zcc: vec![tok_zccs, vec![src_exile_zcc]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

fn is_tracked_token(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else {
        return false;
    };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else {
        return false;
    };
    let Some((died, _)) = item.died else {
        return false;
    };
    let (Some(ts), Some(zs)) = (dt.targets.first(), dt.target_zcc.first()) else {
        return false;
    };
    ts.iter()
        .zip(zs.iter())
        .any(|(t, z)| *t == Target::Obj(died) && game.obj(died).zcc == *z + 1)
}

fn return_source(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(holder) = cx.item.from_delayed else {
        return Some(());
    };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else {
        return Some(());
    };
    let Some(Target::Obj(src)) = dt.targets.get(1).and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let Some(expected_zcc) = dt.target_zcc.get(1).and_then(|zs| zs.first()).copied() else {
        return Some(());
    };
    let o = game.obj(src);
    if o.zone == Zone::Exile && o.zcc == expected_zcc {
        let owner = o.owner;
        enter_battlefield(game, d, src, owner, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
