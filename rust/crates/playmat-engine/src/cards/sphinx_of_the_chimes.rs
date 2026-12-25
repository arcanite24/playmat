//! Sphinx of the Chimes: "Flying. Discard two nonland cards with the same name: Draw four cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "SphinxOfTheChimes.DiscardTwoNonlandCardsWithTheSameNameCost",
    can_pay,
    pay,
)];

/// Nonland cards in `seat`'s hand that have at least one other nonland card with the same name in hand.
fn eligible_first(game: &Game, seat: Seat) -> Vec<ObjId> {
    let hand = &game.player(seat).hand;
    let nonlands: Vec<(ObjId, &str)> = hand
        .iter()
        .copied()
        .filter(|&c| !game.has_type(c, CardType::Land))
        .map(|c| (c, game.obj(c).name()))
        .collect();
    nonlands
        .iter()
        .filter(|(id, name)| nonlands.iter().any(|(other, oname)| other != id && oname == name))
        .map(|(id, _)| *id)
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !eligible_first(game, cx.seat).is_empty()
}

/// Discards two nonland cards with the same name from your hand.
fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let first_opts = eligible_first(game, cx.seat);
    if first_opts.is_empty() {
        return Some(false);
    }
    let first_pick = choose_cards(game, d, cx.seat, &first_opts, &first_opts, 1, 1, "nonland card to discard")?;
    let Some(&first) = first_pick.first() else {
        return Some(false);
    };
    let name = game.obj(first).name().to_string();
    let second_opts: Vec<ObjId> = game
        .player(cx.seat)
        .hand
        .iter()
        .copied()
        .filter(|&c| c != first && !game.has_type(c, CardType::Land) && game.obj(c).name() == name)
        .collect();
    if second_opts.is_empty() {
        return Some(false);
    }
    let second_pick = choose_cards(
        game,
        d,
        cx.seat,
        &second_opts,
        &second_opts,
        1,
        1,
        "second nonland card with the same name to discard",
    )?;
    let Some(&second) = second_pick.first() else {
        return Some(false);
    };
    if game.obj(first).zone != Zone::Hand || game.obj(second).zone != Zone::Hand {
        return Some(false);
    }
    discard_card(game, cx.seat, first);
    discard_card(game, cx.seat, second);
    game.discarded_cards();
    Some(true)
}
