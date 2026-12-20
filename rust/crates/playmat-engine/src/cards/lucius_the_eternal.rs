//! Lucius the Eternal: "Armor of Shrieking Souls - When Lucius the Eternal dies, exile it and choose target creature
//! an opponent controls. When that creature leaves the battlefield, return Lucius the Eternal from exile to the
//! battlefield under its owner's control."

use super::*;
use crate::card::AbilityDef;
use crate::state::DelayedTrigger;

const DELAYED: &str = "LuciusTheEternal.LuciusTheEternalDelayedTriggeredAbility";
const RETURN: &str = "LuciusTheEternal.LuciusTheEternalReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LuciusTheEternal.LuciusTheEternalEffect", apply),
    Handler::effect(RETURN, return_lucius),
    Handler::trigger(
        DELAYED,
        "new LeavesBattlefieldAllTriggeredAbility(new ReturnFromExileForSourceEffect(Zone.BATTLEFIELD), StaticFilters.FILTER_PERMANENT)",
        delayed_check,
    ),
];

/// Exiles Lucius if still in the graveyard with its trigger zone-change count, then creates a delayed trigger that
/// returns it from exile when the targeted creature leaves the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let target_zcc = game.obj(target).zcc;

    if game.obj(src).zone == Zone::Graveyard && game.obj(src).zcc == cx.source.1 {
        game.move_to(src, Zone::Exile);
    }
    let exiled_zcc = if game.obj(src).zone == Zone::Exile { game.obj(src).zcc } else { u32::MAX };

    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let ret_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN})).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::default(), to_hand: false },
        effects: vec![ret_effect],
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
        check: Some(check),
        rule: "When that creature leaves the battlefield, return this card from exile to the battlefield under its owner's control.".into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: (src, exiled_zcc),
        targets: vec![vec![Target::Obj(target), Target::Obj(src)]],
        target_zcc: vec![vec![target_zcc, exiled_zcc]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

/// Checks that the permanent leaving the battlefield is the tracked creature with its saved zone-change count.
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
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|ts| ts.first()).copied() else { return false };
    let Some(target_zcc) = dt.target_zcc.first().and_then(|zs| zs.first()).copied() else { return false };
    item.left == Some(target) && game.obj(target).zcc == target_zcc
}

/// Returns Lucius from exile to the battlefield under its owner's control if it is still that exiled card.
fn return_lucius(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(holder) = cx.item.from_delayed else { return Some(()) };
    let Some((lucius, exiled_zcc)) = game.delayed_triggers.iter().find(|d| d.holder == holder).and_then(|dt| {
        let Target::Obj(id) = dt.targets.first().and_then(|ts| ts.get(1)).copied()? else {
            return None;
        };
        let zcc = dt.target_zcc.first().and_then(|zs| zs.get(1)).copied()?;
        Some((id, zcc))
    }) else {
        return Some(());
    };
    if !game.obj(lucius).token
        && game.obj(lucius).zone == Zone::Exile
        && game.obj(lucius).zcc == exiled_zcc
    {
        let owner = game.obj(lucius).owner;
        put_onto_battlefield(game, d, lucius, owner);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
