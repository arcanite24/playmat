//! Marchesa, the Black Rose: "Dethrone. Other creatures you control have dethrone. Whenever a creature you control
//! with a +1/+1 counter on it dies, return that card to the battlefield under your control at the beginning of the
//! next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MarchesaTheBlackRose.MarchesaTheBlackRoseTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new MarchesaTheBlackRoseEffect(), false, StaticFilters.FILTER_CONTROLLED_CREATURE, true)",
        controlled_with_plus_one_counter,
    ),
    Handler::effect("MarchesaTheBlackRose.MarchesaTheBlackRoseEffect", schedule_return),
];

/// Matches creatures you control that had at least one +1/+1 counter on them as they died.
fn controlled_with_plus_one_counter(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some((died, ctrl)) = item.died else {
        return false;
    };
    if ctrl != item.controller {
        return false;
    }
    game.watch
        .left_battlefield
        .iter()
        .rev()
        .find(|l| l.id == died && l.died)
        .is_some_and(|l| l.counters.iter().any(|(name, n)| name == "+1/+1" && *n > 0))
}

/// Schedules a delayed trigger at the beginning of the next end step to return the died card to the battlefield under
/// your control.
fn schedule_return(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((card, _)) = cx.item.died else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    let e = EffectDef::CreateNextEndStepDelayedEffect {
        effects: vec![EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
            tapped: false,
            owner: false,
            from_exile: false,
            transformed: false,
            counters: None,
            attacking: false,
        }],
        rule: "At the beginning of the next end step, return that card to the battlefield under your control at the beginning of the next end step.".into(),
        fixed_targets: true,
        your_next_end_step: false,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(card)]);
    if d.stopped() {
        return None;
    }
    Some(())
}
