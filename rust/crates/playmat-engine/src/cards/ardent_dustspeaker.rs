//! Ardent Dustspeaker: "Whenever Ardent Dustspeaker attacks, you may put an instant or sorcery card from your
//! graveyard on the bottom of your library. If you do, exile the top two cards of your library. You may play those
//! cards this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "ArdentDustspeaker.ArdentDustspeakerCost",
    can_pay,
    pay,
)
.filters(&["StaticFilters.FILTER_CARD_INSTANT_OR_SORCERY"])];

fn candidates(game: &Game, cx: &PayCostCx) -> Vec<ObjId> {
    let Some(filter) = cx.filters.first() else {
        return Vec::new();
    };
    game.player(cx.seat)
        .graveyard
        .iter()
        .copied()
        .filter(|&id| game.filter_matches(filter, cx.seat, Some(cx.source), id))
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !candidates(game, cx).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let objs = candidates(game, cx);
    if objs.is_empty() {
        return Some(false);
    }
    let chosen = pick_objects(game, d, cx.seat, &objs, 1, 1)?;
    let Some(&card) = chosen.first() else {
        return Some(false);
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(false);
    }
    let owner = game.obj(card).owner;
    game.move_to(card, Zone::Library);
    game.player_mut(owner).library.retain(|&c| c != card);
    game.player_mut(owner).library.push(card);
    Some(true)
}
