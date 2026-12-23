//! Metalworker: "{T}: Reveal any number of artifact cards in your hand. Add {C}{C} for each card revealed this way."

use super::*;
use crate::card::Mana;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[Handler::mana(
    "Metalworker.MetalworkerManaEffect",
    net,
    produce,
)];

fn artifact_cards_in_hand(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.player(seat)
        .hand
        .iter()
        .copied()
        .filter(|&id| game.obj(id).def.is(CardType::Artifact))
        .collect()
}

fn net(game: &Game, cx: &ManaCx) -> Mana {
    let count = artifact_cards_in_hand(game, cx.seat).len() as u32;
    Mana { colorless: count * 2, ..Mana::default() }
}

fn produce(game: &mut Game, d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    let artifacts = artifact_cards_in_hand(game, cx.seat);
    if artifacts.is_empty() {
        return Some(Mana::default());
    }
    let max = artifacts.len();
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &artifacts,
        &artifacts,
        0,
        max,
        "artifact cards to reveal",
    )?;
    let count = chosen.len() as u32;
    let zcc = game.obj(cx.source).zcc;
    let cards: Vec<(ObjId, Zone)> = chosen.into_iter().map(|id| (id, Zone::Hand)).collect();
    game.revealed.push(Revealed { source: cx.source, zcc, paren: false, cards });
    Some(Mana { colorless: count * 2, ..Mana::default() })
}
