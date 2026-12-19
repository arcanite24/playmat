//! Phantasmal Mount: "{T}: Target creature you control with toughness 2 or less gets +1/+1 and gains flying until end
//! of turn. When Phantasmal Mount leaves the battlefield this turn, sacrifice that creature. When the creature leaves
//! the battlefield this turn, sacrifice Phantasmal Mount."

use super::*;

const DELAYED_CHECK: &str = "PhantasmalMount.PhantasmalMountDelayedTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PhantasmalMount.PhantasmalMountEffect", apply),
    Handler::trigger(
        DELAYED_CHECK,
        "new LeavesBattlefieldAllTriggeredAbility(new SacrificeTargetEffect(), StaticFilters.FILTER_PERMANENT)",
        check_left,
    ),
];

/// Boosts the target creature +1/+1 and grants flying until end of turn, then registers two one-shot delayed
/// leaves-the-battlefield triggers for this turn linking the Mount and the target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_zcc = game.obj(target).zcc;
    boost(game, target, 1, 1, Duration::EndOfTurn);
    grant(game, target, &AbilityDef::FlyingAbility);

    // Trigger 1: when Phantasmal Mount leaves the battlefield this turn, sacrifice target creature.
    push_delayed_leave_trigger(game, you, cx.source, cx.source, (target, target_zcc));
    // Trigger 2: when target creature leaves the battlefield this turn, sacrifice Phantasmal Mount.
    push_delayed_leave_trigger(game, you, cx.source, (target, target_zcc), cx.source);
    Some(())
}

fn push_delayed_leave_trigger(
    game: &mut Game,
    controller: Seat,
    source: (ObjId, u32),
    watched: (ObjId, u32),
    to_sacrifice: (ObjId, u32),
) {
    let check = serde_json::from_value::<TriggerHandler>(serde_json::json!(DELAYED_CHECK)).ok();
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::of(vec![]), to_hand: false },
        effects: vec![EffectDef::SacrificeTargetEffect],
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
        check,
        rule: "this left the battlefield".into(),
    };
    let mut def = (*game.obj(source.0).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), controller, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source,
        targets: vec![vec![Target::Obj(to_sacrifice.0)], vec![Target::Obj(watched.0)]],
        target_zcc: vec![vec![to_sacrifice.1], vec![watched.1]],
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
}

/// Checks whether the permanent that left the battlefield matches the watched permanent stored in `dt.targets[1]`.
fn check_left(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(left) = item.left else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == h) else { return false };
    let Some(Target::Obj(watched)) = dt.targets.get(1).and_then(|g| g.first()) else { return false };
    let Some(&watched_zcc) = dt.target_zcc.get(1).and_then(|g| g.first()) else { return false };
    left == *watched && (game.obj(left).zcc == watched_zcc || game.obj(left).zcc == watched_zcc + 1)
}
