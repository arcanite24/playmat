//! Conspiracy Theorist: "Whenever Conspiracy Theorist attacks, you may pay {1} and discard a card. If you do, draw a
//! card. Whenever you discard one or more nonland cards, you may exile one of them from your graveyard. If you do,
//! you may cast it this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ConspiracyTheorist.ConspiracyTheoristAbility",
        "new DiscardOneOrMoreCardsTriggeredAbility(Zone.BATTLEFIELD, new ConspiracyTheoristEffect(), false, StaticFilters.FILTER_CARD_NON_LAND)",
        any_batch,
    ),
    Handler::effect("ConspiracyTheorist.ConspiracyTheoristEffect", apply),
];

/// Offers to exile one of the discarded nonland cards still in the graveyard. If exiled, its controller may cast it
/// this turn (`CardUtil.makeCardPlayable(..., true, Duration.EndOfTurn, false)`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = cx
        .item
        .batch
        .iter()
        .filter(|(c, z, _)| {
            game.obj(*c).zone == Zone::Graveyard && game.obj(*c).zcc == *z && !game.has_type(*c, CardType::Land)
        })
        .map(|(c, _, _)| *c)
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Exile a card?")? {
        return Some(());
    }
    let chosen = loop {
        match ask(game, d, you, &Query::Cards { objs: cards.clone(), required: true }) {
            Answer::Obj(o) if cards.contains(&o) => break o,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    game.move_to(chosen, Zone::Exile);
    if game.obj(chosen).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(chosen);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.cast_only = true;
        o.any_mana = false;
    }
    Some(())
}
