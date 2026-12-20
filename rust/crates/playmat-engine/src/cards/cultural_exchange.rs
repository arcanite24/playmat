//! Cultural Exchange: "Choose any number of creatures target player controls. Choose the same number of creatures
//! another target player controls. Those players exchange control of those creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CulturalExchange.CulturalExchangeEffect", apply)];

/// Exchanges control of an equal chosen number of creatures between the two targeted players.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players: Vec<Seat> = cx
        .legal
        .first()
        .map(|ts| ts.iter().filter_map(|t| if let Target::Player(p) = t { Some(*p) } else { None }).collect())
        .unwrap_or_default();
    let (Some(&player1), Some(&player2)) = (players.first(), players.get(1)) else {
        return Some(());
    };
    let creatures1: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == player1 && game.has_type(id, CardType::Creature)
        })
        .collect();
    let creatures2: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == player2 && game.has_type(id, CardType::Creature)
        })
        .collect();
    let max_switch = creatures1.len().min(creatures2.len());
    if max_switch == 0 {
        return Some(());
    }
    let chosen1 = choose_cards(game, d, you, &creatures1, &creatures1, 0, max_switch, "")?;
    let count = chosen1.len();
    if count == 0 {
        return Some(());
    }
    let chosen2 = choose_cards(game, d, you, &creatures2, &creatures2, count, count, "")?;
    if chosen2.len() != count {
        return Some(());
    }
    for creature in chosen1 {
        if game.obj(creature).zone == Zone::Battlefield {
            if log::kept(game) {
                let line = format!("{} gains control of {}", log::player(player2), log::object(game, creature));
                log::inform(game, line);
            }
            let before = game.obj(creature).controller;
            let zcc = game.obj(creature).zcc;
            game.control_changes.push(crate::state::ControlChange {
                target: creature,
                zcc,
                to: player2,
                before,
                until: crate::state::ControlUntil::Forever,
            });
            if before != player2 {
                set_controller(game, creature, player2);
            }
        }
    }
    for creature in chosen2 {
        if game.obj(creature).zone == Zone::Battlefield {
            if log::kept(game) {
                let line = format!("{} gains control of {}", log::player(player1), log::object(game, creature));
                log::inform(game, line);
            }
            let before = game.obj(creature).controller;
            let zcc = game.obj(creature).zcc;
            game.control_changes.push(crate::state::ControlChange {
                target: creature,
                zcc,
                to: player1,
                before,
                until: crate::state::ControlUntil::Forever,
            });
            if before != player1 {
                set_controller(game, creature, player1);
            }
        }
    }
    refresh_control(game);
    Some(())
}
