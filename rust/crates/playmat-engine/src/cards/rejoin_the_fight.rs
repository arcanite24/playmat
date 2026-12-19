//! Rejoin the Fight: "Mill three cards. Then starting with the next opponent in turn order, each opponent chooses a
//! creature card in your graveyard that hasn't been chosen. Return each card chosen this way to the battlefield under
//! your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RejoinTheFight.RejoinTheFightEffect", apply)];

/// Starting with the next opponent in turn order, each opponent chooses an unchosen creature card in your graveyard,
/// and all chosen cards are returned to the battlefield under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Creature))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut to_play = Vec::new();
    for i in 1..game.seats() {
        if cards.is_empty() {
            break;
        }
        let opp = (you + i) % game.seats();
        if game.player(opp).lost {
            continue;
        }
        let chosen = choose_cards(game, d, opp, &cards, &cards, 1, 1, "")?;
        if let Some(&card) = chosen.first() {
            if log::kept(game) {
                log::inform(game, format!("{} chooses {}", log::player(opp), log::object(game, card)));
            }
            to_play.push(card);
            cards.retain(|&c| c != card);
        }
    }
    for card in to_play {
        if game.obj(card).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
