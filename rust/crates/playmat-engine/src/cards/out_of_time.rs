//! Out of Time: "Vanishing. When Out of Time enters, untap all creatures, then those creatures phase out until Out of
//! Time leaves the battlefield. Put a time counter on Out of Time for each creature that phased out this way."

use super::*;
use crate::card::Filter;
use crate::state::{DelayedTrigger, ResolvedStatic};

const PHASE_PREVENT: &str = "OutOfTime.OutOfTimeReplacementEffect";
const DELAYED_CHECK: &str = "OutOfTime.OutOfTimeDelayedTriggeredAbility";
const LEAVES_EFFECT: &str = "OutOfTime.OutOfTimeLeavesBattlefieldEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OutOfTime.OutOfTimePhaseOutEffect", apply),
    Handler::rule(PHASE_PREVENT, Rule::CantPhaseIn(cant_phase_in)).lasting(),
    Handler::trigger(
        DELAYED_CHECK,
        "new LeavesBattlefieldAllTriggeredAbility(new DestroyTargetEffect(true), StaticFilters.FILTER_PERMANENT)",
        source_left,
    ),
    Handler::effect(LEAVES_EFFECT, phase_in_all),
];

/// Untaps all creatures; if Out of Time is still on the battlefield, phases them out until it leaves and puts that
/// many time counters on Out of Time.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    for &c in &creatures {
        untap_permanent(game, c);
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let num_creatures = creatures.len() as i32;
    let mut phased: Vec<(ObjId, u32)> = Vec::with_capacity(creatures.len());
    for c in creatures {
        let zcc = game.obj(c).zcc;
        if phase_out(game, c) {
            phased.push((c, zcc));
        }
    }
    add_counters_by(game, src, "time", num_creatures, Some(you));

    let mut static_targets = Vec::with_capacity(phased.len() + 1);
    static_targets.push((Target::Obj(src), src_zcc));
    for &(c, zcc) in &phased {
        static_targets.push((Target::Obj(c), zcc));
    }
    let prevent_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PHASE_PREVENT})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: prevent_effect,
        source: src,
        controller: you,
        timestamp,
        targets: static_targets,
        until_turn_of: None,
        lasting: true,
    });

    let leaves_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": LEAVES_EFFECT})).ok()?;
    let leaves_check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED_CHECK)).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::default(), to_hand: false },
        effects: vec![leaves_effect],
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
        rule: "Those creatures phase back in when Out of Time leaves the battlefield.".into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    let target_objs: Vec<Target> = phased.iter().map(|&(c, _)| Target::Obj(c)).collect();
    let target_zccs: Vec<u32> = phased.iter().map(|&(_, z)| z).collect();
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: (src, src_zcc),
        targets: vec![target_objs],
        target_zcc: vec![target_zccs],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

fn cant_phase_in(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some((Target::Obj(src), src_zcc)) = cx.targets.first().copied() else {
        return false;
    };
    let s = game.obj(src);
    if s.zone != Zone::Battlefield || s.phased_out || s.zcc != src_zcc {
        return false;
    }
    cx.targets[1..].iter().any(|(t, z)| *t == Target::Obj(id) && game.obj(id).zcc == *z)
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

fn phase_in_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(h) = cx.item.from_delayed else {
        return Some(());
    };
    let Some(pos) = game.delayed_triggers.iter().position(|dt| dt.holder == h) else {
        return Some(());
    };
    let dt = game.delayed_triggers.remove(pos);
    if let (Some(ts), Some(zs)) = (dt.targets.first(), dt.target_zcc.first()) {
        for (t, z) in ts.iter().zip(zs.iter()) {
            if let Target::Obj(c) = *t {
                let o = game.obj(c);
                if o.zone == Zone::Battlefield && o.zcc == *z && o.phased_out {
                    game.phase_in(c);
                }
            }
        }
    }
    Some(())
}
