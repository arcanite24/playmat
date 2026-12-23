//! Sacellum Godspeaker: "{T}: Reveal any number of creature cards with power 5 or greater from your hand. Add {G}
//! for each card revealed this way."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] =
    &[Handler::mana("SacellumGodspeaker.SacellumGodspeakerEffect", net_mana, produce_mana)];

fn eligible(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.player(seat)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature) && game.obj(c).def.power >= 5)
        .collect()
}

fn net_mana(game: &Game, cx: &ManaCx) -> Mana {
    let n = eligible(game, cx.seat).len() as u32;
    if n == 0 {
        Mana::default()
    } else {
        Mana::of(Color::G, n)
    }
}

fn produce_mana(game: &mut Game, d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    let hand = game.player(cx.seat).hand.clone();
    let cand = eligible(game, cx.seat);
    if cand.is_empty() {
        return Some(Mana::default());
    }
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &hand,
        &cand,
        0,
        cand.len(),
        "creature cards with power 5 or greater from your hand",
    )?;
    if chosen.is_empty() {
        return Some(Mana::default());
    }
    if log::kept(game) {
        let names = chosen.iter().map(|&c| log::object(game, c)).collect::<Vec<_>>().join(", ");
        log::inform(game, format!("{} reveals {}", log::player(cx.seat), names));
    }
    Some(Mana::of(Color::G, chosen.len() as u32))
}
