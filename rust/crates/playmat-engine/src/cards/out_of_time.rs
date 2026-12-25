//! Out of Time: "Vanishing. When Out of Time enters, untap all creatures, then those creatures phase out until Out of
//! Time leaves the battlefield. Put a time counter on Out of Time for each creature that phased out this way."

use super::*;
use crate::state::ResolvedStatic;

const PHASE_PREVENT: &str = "OutOfTime.OutOfTimeReplacementEffect";
const LEAVES_PHASE_IN: &str = "OutOfTime.OutOfTimeLeavesPhaseInEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OutOfTime.OutOfTimePhaseOutEffect", apply),
    Handler::rule(PHASE_PREVENT, Rule::CantPhaseIn(cant_phase_in)).lasting(),
    Handler::replacement(LEAVES_PHASE_IN, &[EventType::ZoneChange], leaves_applies, leaves_replace).lasting(),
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
    let leaves_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": LEAVES_PHASE_IN})).ok()?;
    let ts1 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: prevent_effect,
        source: src,
        controller: you,
        timestamp: ts1,
        targets: static_targets.clone(),
        until_turn_of: None,
        lasting: true,
    });
    let ts2 = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: leaves_effect,
        source: src,
        controller: you,
        timestamp: ts2,
        targets: static_targets,
        until_turn_of: None,
        lasting: true,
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

fn leaves_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some((Target::Obj(src), src_zcc)) = cx.targets.first().copied() else {
        return false;
    };
    ev.target == Some(src)
        && ev.from == Some(Zone::Battlefield)
        && ev.to != Some(Zone::Battlefield)
        && game.obj(src).zcc == src_zcc
}

fn leaves_replace(game: &mut Game, cx: &StaticCx, _ev: &mut Event) -> bool {
    let to_phase_in: Vec<(ObjId, u32)> = cx
        .targets
        .iter()
        .skip(1)
        .filter_map(|&(t, z)| match t {
            Target::Obj(c) => Some((c, z)),
            _ => None,
        })
        .collect();
    for (c, z) in to_phase_in {
        let o = game.obj(c);
        if o.zone == Zone::Battlefield && o.zcc == z && o.phased_out {
            game.phase_in(c);
        }
    }
    false
}
