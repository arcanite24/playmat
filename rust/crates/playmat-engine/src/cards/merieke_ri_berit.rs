//! Merieke Ri Berit: "Merieke Ri Berit doesn't untap during your untap step. {T}: Gain control of target creature for
//! as long as you control Merieke Ri Berit. When Merieke Ri Berit leaves the battlefield or becomes untapped, destroy
//! that creature. It can't be regenerated."

use super::*;
use crate::card::Filter;
use crate::state::{DelayedTrigger, Grant};

const LEAVES_CHECK: &str = "MeriekeRiBerit.MeriekeRiBeritDelayedLeavesCheck";
const UNTAP_CHECK: &str = "MeriekeRiBerit.MeriekeRiBeritDelayedUntapCheck";
const DESTROY_EFFECT: &str = "MeriekeRiBerit.MeriekeRiBeritDestroyEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MeriekeRiBerit.MeriekeRiBeritCreateDelayedTriggerEffect", apply),
    Handler::trigger(
        LEAVES_CHECK,
        "new LeavesBattlefieldAllTriggeredAbility(new DestroyTargetEffect(true), StaticFilters.FILTER_PERMANENT)",
        source_left,
    ),
    Handler::trigger(
        UNTAP_CHECK,
        "new UntapTriggeredAbility(new DestroyTargetEffect(true))",
        source_untapped,
    ),
    Handler::effect(DESTROY_EFFECT, destroy_linked),
];

/// Registers a delayed trigger for when Merieke Ri Berit leaves the battlefield and grants a paired untap trigger on
/// Merieke Ri Berit itself (since `fire_untapped` checks abilities on the untapped permanent). Whichever fires first
/// destroys the targeted creature (can't be regenerated) and removes the delayed trigger so it only fires once.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_zcc = game.obj(target).zcc;

    let destroy_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DESTROY_EFFECT})).ok()?;
    let leaves_check = serde_json::from_value(serde_json::json!(LEAVES_CHECK)).ok()?;
    let untap_check = serde_json::from_value(serde_json::json!(UNTAP_CHECK)).ok()?;

    let leaves_ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::of(vec![]), to_hand: false },
        effects: vec![destroy_effect.clone()],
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
        rule: "When {this} leaves the battlefield or becomes untapped, destroy that creature. It can't be regenerated.".into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![leaves_ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;

    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: (src, src_zcc),
        targets: vec![vec![Target::Obj(target)], vec![Target::Obj(src)]],
        target_zcc: vec![vec![target_zcc], vec![src_zcc]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });

    if cx.source_on_battlefield(game) {
        let untap_ability = AbilityDef::TriggeredAbility {
            on: Trigger::BecomesUntapped,
            effects: vec![destroy_effect],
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
            check: Some(untap_check),
            rule: "When {this} leaves the battlefield or becomes untapped, destroy that creature. It can't be regenerated.".into(),
        };
        if !game.grants.iter().any(|g| g.target == src && g.zcc == src_zcc && g.ability == untap_ability) {
            Arc::make_mut(&mut game.grants).push(Grant {
                target: src,
                zcc: src_zcc,
                ability: untap_ability,
                until_end_of_turn: false,
                until_turn_of: None,
            });
        }
    }
    Some(())
}

/// Returns true when the permanent leaving the battlefield is the exact Merieke Ri Berit instance for this trigger.
fn source_left(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(left) = item.left else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == h) else { return false };
    left == dt.source.0 && game.obj(left).zcc == dt.source.1 + 1
}

/// Returns true while at least one Merieke delayed trigger for this source is still active.
fn source_untapped(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let src = item.card;
    let src_zcc = game.obj(src).zcc;
    game.delayed_triggers.iter().any(|dt| is_merieke_holder(game, dt, src, src_zcc))
}

fn is_merieke_holder(game: &Game, dt: &DelayedTrigger, src: ObjId, src_zcc: u32) -> bool {
    dt.source == (src, src_zcc)
        && game.obj(dt.holder).def.abilities.iter().any(|a| {
            matches!(a, AbilityDef::TriggeredAbility { check: Some(c), .. } if c.java() == LEAVES_CHECK)
        })
}

/// Destroys the linked creature(s) without allowing regeneration and consumes the matching delayed trigger(s).
fn destroy_linked(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut to_destroy: Vec<(ObjId, u32)> = Vec::new();
    if let Some(h) = cx.item.from_delayed {
        if let Some(pos) = game.delayed_triggers.iter().position(|dt| dt.holder == h) {
            let dt = game.delayed_triggers.remove(pos);
            if let (Some(ts), Some(zs)) = (dt.targets.first(), dt.target_zcc.first()) {
                for (t, z) in ts.iter().zip(zs.iter()) {
                    if let Target::Obj(o) = *t {
                        to_destroy.push((o, *z));
                    }
                }
            }
        }
    } else {
        let (src, src_zcc) = cx.source;
        let matching: Vec<ObjId> = game
            .delayed_triggers
            .iter()
            .filter(|dt| is_merieke_holder(game, dt, src, src_zcc))
            .map(|dt| dt.holder)
            .collect();
        for h in matching {
            if let Some(pos) = game.delayed_triggers.iter().position(|dt| dt.holder == h) {
                let dt = game.delayed_triggers.remove(pos);
                if let (Some(ts), Some(zs)) = (dt.targets.first(), dt.target_zcc.first()) {
                    for (t, z) in ts.iter().zip(zs.iter()) {
                        if let Target::Obj(o) = *t {
                            to_destroy.push((o, *z));
                        }
                    }
                }
            }
        }
    }
    for (o, zcc) in to_destroy {
        if game.obj(o).zone == Zone::Battlefield && game.obj(o).zcc == zcc {
            destroy_with(game, o, false);
        }
    }
    Some(())
}
