//! Nettling Imp: "{T}: Choose target non-Wall creature the active player has controlled continuously since the
//! beginning of the turn. That creature attacks this turn if able. If it doesn't, destroy it at the beginning of
//! the next end step. Activate only during an opponent's turn, before attackers are declared."

use super::*;
use crate::state::Step;

const DELAYED_DESTROY: &str = "NettlingImp.DelayedDestroyIfDidntAttack";

pub const HANDLERS: &[Handler] = &[
    Handler::condition("NettlingImp.NettlingImpTurnCondition", before_attackers_on_opp_turn),
    Handler::effect("NettlingImp.NettlingImpDelayedDestroyEffect", schedule_destroy),
    Handler::effect(DELAYED_DESTROY, destroy_if_didnt_attack),
];

fn before_attackers_on_opp_turn(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.active != Some(you)
        && matches!(
            game.step,
            Some(Step::Untap | Step::Upkeep | Step::Draw | Step::PrecombatMain | Step::BeginCombat)
        )
}

fn schedule_destroy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DELAYED_DESTROY})).ok()?;
    let delayed = crate::state::Delayed {
        rule: "Destroy it at the beginning of the next end step if it didn't attack this turn.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![eff],
        source_zcc: cx.source.1,
        fixed: vec![(target, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

fn destroy_if_didnt_attack(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let o = game.obj(target);
    if o.zone == Zone::Battlefield && !game.attacked_this_turn.contains(&(target, o.zcc)) {
        destroy(game, target);
    }
    Some(())
}
