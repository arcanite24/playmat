//! Polluted Cistern // Dim Oubliette: "Whenever one or more cards are put into your graveyard from your library,
//! each opponent loses 1 life for each card type among those cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PollutedCisternDimOubliette.PollutedCisternTriggeredAbility",
        "new ZoneChangeBatchTriggeredAbility(new LoseLifeOpponentsEffect(PollutedCisternValue.instance), Zone.LIBRARY, Zone.GRAVEYARD, new FilterCard(), TargetController.YOU, true)",
        any_batch,
    ),
    Handler::value("PollutedCisternDimOubliette.PollutedCisternValue", card_types_in_batch),
];

fn card_types_in_batch(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(item) = game.resolving_item.as_ref() else {
        return 0;
    };
    let mut seen: Vec<CardType> = Vec::new();
    for &(id, _, _) in &item.batch {
        for &t in &game.obj(id).def.types {
            if !seen.contains(&t) {
                seen.push(t);
            }
        }
    }
    seen.len() as i32
}
