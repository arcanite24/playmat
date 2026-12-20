//! Kjeldoran Guard: "{T}: Target creature gets +1/+1 until end of turn. When that creature leaves the battlefield this
//! turn, sacrifice Kjeldoran Guard. Activate only during combat and only if defending player controls no snow lands."

use super::*;

const DELAYED: &str = "KjeldoranGuard.KjeldoranGuardDelayedTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KjeldoranGuard.KjeldoranGuardEffect", apply),
    Handler::trigger(
        DELAYED,
        "new LeavesBattlefieldAllTriggeredAbility(new SacrificeSourceEffect(), StaticFilters.FILTER_PERMANENT)",
        target_left,
    ),
];

/// Gives the target creature +1/+1 until end of turn and creates a one-shot delayed trigger to sacrifice the source
/// (locked in by zone-change count) if that creature leaves the battlefield this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    boost(game, target, 1, 1, Duration::EndOfTurn);
    let target_zcc = game.obj(target).zcc;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: crate::card::Filter::default(), to_hand: false },
        effects: vec![EffectDef::SacrificeSourceEffect],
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
        check: serde_json::from_value::<TriggerHandler>(serde_json::json!(DELAYED)).ok(),
        rule: "When that creature leaves the battlefield, Sacrifice Kjeldoran Guard".into(),
    };
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), cx.controller(), Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Obj(target)]],
        target_zcc: vec![vec![target_zcc]],
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

/// Checks that the permanent that left the battlefield matches the saved creature reference.
fn target_left(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(left) = item.left else { return false };
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    if left != target {
        return false;
    }
    let saved_zcc = dt.target_zcc.first().and_then(|zs| zs.first()).copied().unwrap_or(0);
    let cur_zcc = game.obj(left).zcc;
    cur_zcc == saved_zcc || cur_zcc == saved_zcc + 1
}
