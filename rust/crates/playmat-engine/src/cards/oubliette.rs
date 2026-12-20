//! Oubliette: "When Oubliette enters, target creature phases out until Oubliette leaves the battlefield. Tap that
//! creature as it phases in this way."

use super::*;
use crate::card::Filter;
use crate::state::{DelayedTrigger, ResolvedStatic};

const PHASE_PREVENT: &str = "Oubliette.OubliettePhasePreventEffect";
const DELAYED_CHECK: &str = "Oubliette.OublietteDelayedTriggeredAbility";
const PHASE_IN_EFFECT: &str = "Oubliette.OubliettePhaseInEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Oubliette.OubliettePhaseOutEffect", apply),
    Handler::rule(PHASE_PREVENT, Rule::CantPhaseIn(cant_phase_in)).lasting(),
    Handler::trigger(
        DELAYED_CHECK,
        "new LeavesBattlefieldAllTriggeredAbility(new DestroyTargetEffect(true), StaticFilters.FILTER_PERMANENT)",
        source_left,
    ),
    Handler::effect(PHASE_IN_EFFECT, phase_in_tapped),
];

/// Phases out the targeted creature while Oubliette remains on the battlefield, and sets up a delayed trigger to tap
/// and phase it back in when Oubliette leaves the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).phased_out {
        return Some(());
    }
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let target_zcc = game.obj(target).zcc;

    phase_out(game, target);

    let prevent_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PHASE_PREVENT})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: prevent_effect,
        source: src,
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(target), target_zcc), (Target::Obj(src), src_zcc)],
        until_turn_of: None,
        lasting: true,
    });

    let phase_in_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": PHASE_IN_EFFECT})).ok()?;
    let leaves_check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED_CHECK)).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::default(), to_hand: false },
        effects: vec![phase_in_effect],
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
        check: Some(leaves_check),
        rule: "Tap that creature as it phases in when Oubliette leaves the battlefield.".into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: (src, src_zcc),
        targets: vec![vec![Target::Obj(target)]],
        target_zcc: vec![vec![target_zcc]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

fn cant_phase_in(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && cx.target_obj(game, 1).is_some_and(|s| {
            let o = game.obj(s);
            o.zone == Zone::Battlefield && !o.phased_out
        })
}

fn source_left(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else {
        return false;
    };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(left) = item.left else {
        return false;
    };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == h) else {
        return false;
    };
    left == dt.source.0 && game.obj(left).zcc == dt.source.1 + 1
}

fn phase_in_tapped(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(h) = cx.item.from_delayed else {
        return Some(());
    };
    let Some(pos) = game.delayed_triggers.iter().position(|dt| dt.holder == h) else {
        return Some(());
    };
    let dt = game.delayed_triggers.remove(pos);
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let Some(target_zcc) = dt.target_zcc.first().and_then(|zs| zs.first()).copied() else {
        return Some(());
    };
    let o = game.obj(target);
    if o.zone == Zone::Battlefield && o.zcc == target_zcc && o.phased_out {
        game.obj_mut(target).tapped = true;
        game.phase_in(target);
    }
    Some(())
}
