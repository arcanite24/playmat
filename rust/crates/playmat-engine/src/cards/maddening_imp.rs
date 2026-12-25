//! Maddening Imp: "Flying. {T}: Non-Wall creatures the active player controls attack this turn if able. At the
//! beginning of the next end step, destroy each of those creatures that didn't attack this turn. Activate only
//! during an opponent's turn and only before combat."

use super::*;
use crate::state::Step;

const DELAYED_DESTROY: &str = "MaddeningImp.DelayedDestroyIfDidntAttack";

pub const HANDLERS: &[Handler] = &[
    Handler::condition("MaddeningImp.MaddeningImpTurnCondition", before_combat_on_opp_turn),
    Handler::effect("MaddeningImp.MaddeningImpCreateDelayedTriggeredAbilityEffect", schedule_destroy),
    Handler::effect(DELAYED_DESTROY, destroy_if_didnt_attack),
];

fn before_combat_on_opp_turn(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.active != Some(you) && matches!(game.step, Some(Step::Untap | Step::Upkeep | Step::Draw | Step::PrecombatMain))
}

fn schedule_destroy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            !o.phased_out
                && o.controller == active
                && game.has_type(p, CardType::Creature)
                && !game.has_subtype(p, "Wall")
        })
        .collect();
    let eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DELAYED_DESTROY})).ok()?;
    let fixed: Vec<(ObjId, u32)> = creatures.into_iter().map(|id| (id, game.obj(id).zcc)).collect();
    // Matches `MaddeningImp.java`: always schedules the delayed trigger even when no matching creatures exist, and
    // `AtTheBeginOfNextEndStepDelayedTriggeredAbility` prepends its trigger phrase to the effect's static text.
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, At the beginning of the next end step, destroy each of those creatures that didn't attack this turn."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![eff],
        source_zcc: cx.source.1,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

fn destroy_if_didnt_attack(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for target in cx.objs(0) {
        let o = game.obj(target);
        if o.zone == Zone::Battlefield && !game.attacked_this_turn.contains(&(target, o.zcc)) {
            destroy(game, target);
        }
    }
    Some(())
}
