//! Out of the Tombs: "At the beginning of your upkeep, put two eon counters on Out of the Tombs, then mill cards equal
//! to the number of eon counters on it. If you would draw a card while your library has no cards in it, instead return
//! a creature card from your graveyard to the battlefield. If you can't, you lose the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "OutOfTheTombs.OutOfTheTombsReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && game.player(cx.controller).library.is_empty()
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, _cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let you = ev.player;
    let gy = game.player(you).graveyard.clone();
    let creatures: Vec<ObjId> = gy.iter().copied().filter(|&id| game.has_type(id, CardType::Creature)).collect();
    if !creatures.is_empty() {
        let picked = choose_cards(
            game,
            d,
            you,
            &gy,
            &creatures,
            1,
            1,
            "creature card from your graveyard to return to the battlefield",
        )?;
        if let Some(&card) = picked.first() {
            if game.obj(card).zone == Zone::Graveyard {
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
                return Some(true);
            }
        }
    }
    if !cant_lose_or_win(game, you, false) {
        game.player_mut(you).lost = true;
    }
    Some(true)
}
