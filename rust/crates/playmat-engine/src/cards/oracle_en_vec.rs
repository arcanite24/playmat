//! Oracle en-Vec: "{T}: Target opponent chooses any number of creatures they control. During that player's next turn,
//! the chosen creatures attack if able, and other creatures can't attack. At the beginning of that turn's end step,
//! destroy each of the chosen creatures that didn't attack this turn. Activate only during your turn."

use super::*;
use crate::state::ResolvedStatic;

const MUST_PRED: &str = "OracleEnVec.MustAttackPredicate";
const CANT_ATTACK: &str = "OracleEnVec.OracleEnVecCantAttackRestrictionEffect";
const DESTROY_EFFECT: &str = "OracleEnVec.OracleEnVecDestroyEffect";
const OPP_TURN_CHECK: &str = "OracleEnVec.OppTurnCheck";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OracleEnVec.OracleEnVecEffect", apply),
    Handler::predicate(MUST_PRED, must_attack_pred),
    Handler::restriction(CANT_ATTACK, cant_attack_applies, &[Restrict::CantAttack(always_cant_attack)]).lasting(),
    Handler::effect(DESTROY_EFFECT, destroy_unattacked),
    Handler::trigger(
        OPP_TURN_CHECK,
        "new BeginningOfEndStepTriggeredAbility(TargetController.ANY, new OracleEnVecDestroyEffect(), false)",
        opp_turn_check,
    ),
];

/// Has target opponent choose any number of creatures they control; marks chosen creatures to attack if able and
/// unchosen creatures as unable to attack until that player's next end step, then schedules the delayed destroy
/// trigger for that turn's end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    if game.player(opp).lost {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature)
        })
        .collect();
    let chosen = choose_cards(game, d, opp, &creatures, &creatures, 0, usize::MAX, "creatures you control")?;
    if chosen.is_empty() {
        return Some(());
    }
    let ts = game.timestamp();
    let must_mark = format!("oracle_en_vec_must_{ts}_{opp}");
    let cant_mark = format!("oracle_en_vec_cant_{ts}");
    let mut chosen_fixed: Vec<(ObjId, u32)> = Vec::new();
    let mut unchosen_targets: Vec<(Target, u32)> = Vec::new();
    for p in creatures {
        let zcc = game.obj(p).zcc;
        if chosen.contains(&p) {
            chosen_fixed.push((p, zcc));
            game.obj_mut(p).marks.push(must_mark.clone());
        } else {
            unchosen_targets.push((Target::Obj(p), zcc));
            game.obj_mut(p).marks.push(cant_mark.clone());
        }
    }
    if !chosen_fixed.is_empty() {
        if let Ok(filter) = serde_json::from_value::<Filter>(serde_json::json!([
            {"p": "card", "handler": MUST_PRED}
        ])) {
            game.attacks_if_able_next.push((you, filter, cx.source_id()));
        }
    }
    if !unchosen_targets.is_empty() {
        if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(CANT_ATTACK)) {
            let effect = EffectDef::CardStatic {
                handler,
                args: vec![ts.to_string()],
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            };
            game.card_statics.push(ResolvedStatic {
                effect,
                source: cx.source_id(),
                controller: you,
                timestamp: ts,
                targets: unchosen_targets,
                until_turn_of: None,
                lasting: true,
            });
        }
    }
    let Ok(ability) = serde_json::from_value::<AbilityDef>(serde_json::json!({
        "class": "TriggeredAbility",
        "on": { "e": "step_begins", "step": "end", "who": "each", "command": true },
        "check": OPP_TURN_CHECK,
        "effects": [{
            "class": "CardEffect",
            "handler": DESTROY_EFFECT,
            "args": [ts.to_string(), opp.to_string()],
        }],
        "rule": "At the beginning of that turn's end step, destroy each of the chosen creatures that didn't attack."
    })) else {
        return Some(());
    };
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Player(opp)]],
        target_zcc: vec![vec![0]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

/// Checks whether the active player is the opponent whose next end step triggers this delayed ability.
fn opp_turn_check(game: &Game, t: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == t.from_delayed && r.card == t.card && r.ability == t.ability)
    {
        return true;
    }
    let Some(holder) = t.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == holder) else { return false };
    matches!(dt.targets.first().and_then(|v| v.first()), Some(Target::Player(opp)) if game.active == Some(*opp))
}

/// Checks whether `id` is marked to attack during the currently active player's turn.
fn must_attack_pred(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(active) = game.active else { return false };
    let suffix = format!("_{active}");
    game.obj(id).marks.iter().any(|m| m.starts_with("oracle_en_vec_must_") && m.ends_with(&suffix))
}

/// Applies to unchosen creatures from this resolution while their restriction mark is still present.
fn cant_attack_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(ts) = cx.args.first() else { return false };
    let mark = format!("oracle_en_vec_cant_{ts}");
    let zcc = game.obj(id).zcc;
    cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc)
        && game.obj(id).marks.contains(&mark)
}

fn always_cant_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

/// Clears the marks placed by this Oracle en-Vec resolution and destroys each chosen creature that is still the same
/// phased-in battlefield permanent and did not attack this turn.
fn destroy_unattacked(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let must_mark = cx
        .args
        .first()
        .zip(cx.args.get(1))
        .map(|(ts, opp)| format!("oracle_en_vec_must_{ts}_{opp}"));
    let cant_mark = cx.args.first().map(|ts| format!("oracle_en_vec_cant_{ts}"));
    let bf: Vec<ObjId> = game.battlefield.iter().copied().collect();
    let mut to_destroy: Vec<(ObjId, u32)> = Vec::new();
    for p in bf {
        let o = game.obj_mut(p);
        let was_must = must_mark.as_ref().is_some_and(|m| o.marks.contains(m));
        let zcc = o.zcc;
        let phased_out = o.phased_out;
        if let Some(ref m) = must_mark {
            o.marks.retain(|x| x != m);
        }
        if let Some(ref m) = cant_mark {
            o.marks.retain(|x| x != m);
        }
        if was_must && !phased_out && !game.attacked_this_turn.contains(&(p, zcc)) {
            to_destroy.push((p, zcc));
        }
    }
    for (p, zcc) in to_destroy {
        let o = game.obj(p);
        if o.zone == Zone::Battlefield && o.zcc == zcc && !o.phased_out {
            destroy(game, p);
        }
    }
    Some(())
}
