//! Order of Succession: "Choose left or right. Starting with you and proceeding in the chosen direction, each player
//! chooses a creature controlled by the next player in that direction. Each player gains control of the creature they
//! chose."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("OrderOfSuccession.OrderOfSuccessionEffect", apply)];

/// Chooses left or right, gathers each player's choice of a creature controlled by the next living player in that
/// direction, and then gives each player permanent control of the creature they chose.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice {
        message: "Choose left or right.".into(),
        choices: vec!["Left".into(), "Right".into()],
    };
    let left = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if t == "Left" => break true,
            Answer::Text(t) if t == "Right" => break false,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let mut order = Vec::new();
    let mut seat = you;
    for _ in 0..game.seats() {
        if !game.player(seat).lost && !order.contains(&seat) {
            order.push(seat);
        }
        seat = game.next_living_seat(seat);
        if order.contains(&seat) {
            break;
        }
    }
    if order.len() <= 1 {
        return Some(());
    }
    if !left {
        order[1..].reverse();
    }
    let mut chosen_pairs: Vec<(Seat, ObjId, u32)> = Vec::new();
    for (i, &current) in order.iter().enumerate() {
        let next = order[(i + 1) % order.len()];
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out && game.obj(p).controller == next && game.has_type(p, CardType::Creature)
            })
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let msg = format!("creature controlled by {}", log::player(next));
        let picked = choose_cards(game, d, current, &candidates, &candidates, 1, 1, &msg)?;
        if let Some(&c) = picked.first() {
            chosen_pairs.push((current, c, game.obj(c).zcc));
        }
    }
    for (player, creature, zcc) in chosen_pairs {
        if game.obj(creature).zone != Zone::Battlefield || game.obj(creature).zcc != zcc {
            continue;
        }
        let before = game.obj(creature).controller;
        game.control_changes.push(ControlChange {
            target: creature,
            zcc,
            to: player,
            before,
            until: ControlUntil::Forever,
        });
        if before != player {
            set_controller(game, creature, player);
        }
        if log::kept(game) {
            let line = format!("{} gains control of {}", log::player(player), game.obj(creature).name());
            log::inform(game, line);
        }
    }
    Some(())
}
