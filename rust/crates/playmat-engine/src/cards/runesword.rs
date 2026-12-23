//! Runesword: "{3}, {T}: Target attacking creature gets +2/+0 until end of turn. When that creature leaves the
//! battlefield this turn, sacrifice Runesword. If the creature deals damage to a creature this turn, the creature
//! dealt damage can't be regenerated this turn. If a creature dealt damage by the targeted creature would die this
//! turn, exile that creature instead."

use super::*;

const DELAYED_CHECK: &str = "Runesword.RuneswordLeaveDelayedTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Runesword.RuneswordCreateTriggeredAbilityEffect", apply),
    Handler::rule(
        "Runesword.RuneswordCantBeRegeneratedEffect",
        Rule::CantRegenerate(cant_regenerate_damaged),
    ),
    Handler::trigger(
        DELAYED_CHECK,
        "new LeavesBattlefieldAllTriggeredAbility(new SacrificeTargetEffect(), StaticFilters.FILTER_PERMANENT)",
        check_left,
    ),
];

/// Creatures dealt damage this turn by the targeted creature cannot be regenerated this turn.
fn cant_regenerate_damaged(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(attacker) = cx.target_obj(game, 0) else {
        return false;
    };
    let zcc = game.obj(id).zcc;
    game.damaged_by_source.iter().any(|&(s, o, z)| s == attacker && o == id && z == zcc)
}

/// Registers a one-shot delayed leaves-the-battlefield trigger for this turn: when the targeted creature leaves the
/// battlefield, sacrifice Runesword.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(src).zone != Zone::Battlefield || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_zcc = game.obj(target).zcc;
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
        rule: format!("When that creature leaves the battlefield this turn, sacrifice {}", game.obj(src).name()),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: (src, src_zcc),
        targets: vec![vec![Target::Obj(src)], vec![Target::Obj(target)]],
        target_zcc: vec![vec![src_zcc], vec![target_zcc]],
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

/// Checks whether the permanent that left the battlefield matches the watched creature stored in `dt.targets[1]`.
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
