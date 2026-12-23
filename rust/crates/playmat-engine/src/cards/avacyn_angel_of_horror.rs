//! Avacyn, Angel of Horror: "Whenever Avacyn or another nontoken creature you control dies, return that card
//! to the battlefield under your control at the beginning of the next end step."
//! (`AvacynAngelOfHorrorTriggeredAbility`, `AvacynAngelOfHorrorEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "AvacynAngelOfHorror.AvacynAngelOfHorrorTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new AvacynAngelOfHorrorEffect(), false, StaticFilters.FILTER_CONTROLLED_CREATURE_NON_TOKEN, true)",
        any_batch,
    ),
    Handler::effect("AvacynAngelOfHorror.AvacynAngelOfHorrorEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return that card to the battlefield under your control.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
            tapped: false,
            owner: false,
            from_exile: false,
            transformed: false,
            counters: None,
            attacking: false,
        }],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}
