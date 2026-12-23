//! Valleymaker: "{T}, Sacrifice a Forest: Choose a player. That player adds {G}{G}{G}."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::mana(
    "Valleymaker.ValleymakerManaEffect",
    net,
    produce,
)];

fn net(_game: &Game, _cx: &ManaCx) -> Mana {
    Mana::of(Color::G, 3)
}

fn produce(game: &mut Game, d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    let players: Vec<Seat> = (0..game.seats()).filter(|&p| !game.player(p).lost).collect();
    if players.is_empty() {
        return Some(Mana::default());
    }
    let chosen = if players.len() == 1 {
        players[0]
    } else {
        let q = Query::Target { players: players.clone(), objs: Vec::new(), required: true };
        loop {
            match ask(game, d, cx.seat, &q) {
                Answer::Target(Target::Player(p)) if players.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if chosen == cx.seat {
        Some(Mana::of(Color::G, 3))
    } else {
        game.player_mut(chosen).mana_pool.colored[Color::G.index()] += 3;
        Some(Mana::default())
    }
}
