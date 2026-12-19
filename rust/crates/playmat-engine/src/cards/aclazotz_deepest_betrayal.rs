//! Aclazotz, Deepest Betrayal // Temple of the Dead:
//! "Whenever Aclazotz attacks, each opponent discards a card. For each opponent who can't, you draw a card."
//! "Whenever an opponent discards a land card, create a 1/1 black Bat creature token with flying."
//! Back face: "{2}{B}, {T}: Transform Temple of the Dead. Activate only if a player has one or fewer cards in hand and
//! only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AclazotzDeepestBetrayal.AclazotzDeepestBetrayalEffect", discard_or_draw),
    Handler::trigger(
        "AclazotzDeepestBetrayal.AclazotzDeepestBetrayalTriggeredAbility",
        "new DiscardsACardOpponentTriggeredAbility(new CreateTokenEffect(new BatToken()), false)",
        discarded_land,
    ),
    Handler::condition("AclazotzDeepestBetrayal.CardsInHandCondition", any_player_fewer_than_two),
];

/// Each opponent (in turn order starting after the controller) chooses a card to discard, then all chosen cards are
/// discarded simultaneously. Draws a card for each opponent who had no card to discard.
fn discard_or_draw(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps = game.opponents_of(you);
    let mut chosen: Vec<(Seat, ObjId)> = Vec::new();
    for &p in &opps {
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let picked = choose_cards(game, d, p, &hand, &hand, 1, 1, "discard")?;
        if let Some(&card) = picked.first() {
            chosen.push((p, card));
        }
    }
    let any_discarded = !chosen.is_empty();
    for (p, card) in &chosen {
        discard_card(game, *p, *card);
    }
    if any_discarded {
        game.discarded_cards();
    }
    let to_draw = opps.len().saturating_sub(chosen.len());
    if to_draw > 0 {
        draw(game, you, to_draw);
    }
    Some(())
}

/// Checks that the card an opponent discarded was a land card.
fn discarded_land(game: &Game, item: &StackItem) -> bool {
    item.discarded.is_some_and(|c| game.has_type(c, CardType::Land))
}

/// `CardsInHandCondition(ComparisonType.FEWER_THAN, 2, TargetController.ANY)`: any active (non-lost) player has 1 or
/// fewer cards in hand.
fn any_player_fewer_than_two(game: &Game, _you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).any(|p| !game.player(p).lost && game.player(p).hand.len() < 2)
}
