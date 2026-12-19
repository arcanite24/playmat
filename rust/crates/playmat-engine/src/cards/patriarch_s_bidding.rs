//! Patriarch's Bidding: "Each player chooses a creature type. Each player returns all creature cards of a type chosen
//! this way from their graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PatriarchsBidding.PatriarchsBiddingEffect", apply)];

/// Has each player in turn order choose a creature type, then has each player return all creature cards of any chosen
/// type from their graveyard to the battlefield under their control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let mut chosen_types: Vec<String> = Vec::new();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let chosen = loop {
            match ask(game, d, p, &q) {
                Answer::Text(t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if log::kept(game) {
            log::inform(game, format!("{}: {} has chosen {}", log::object(game, src), log::player(p), chosen));
        }
        if !chosen_types.contains(&chosen) {
            chosen_types.push(chosen);
        }
    }
    if chosen_types.is_empty() {
        return Some(());
    }
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let cards: Vec<ObjId> = game
            .player(p)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| {
                game.has_type(c, CardType::Creature) && chosen_types.iter().any(|t| game.has_subtype(c, t))
            })
            .collect();
        for c in cards {
            if game.obj(c).zone == Zone::Graveyard {
                enter_battlefield(game, d, c, p, false);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
