//! Peer Pressure: "Choose a creature type. If you control more creatures of that type than each other player, you gain
//! control of all creatures of that type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PeerPressure.PeerPressureEffect", apply)];

/// Chooses a creature type, checks whether the controller strictly controls the most creatures of that type among all
/// players, and if so grants control of all creatures of that type for the rest of the game.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(game, format!("{} has chosen {}", log::player(you), chosen));
    }
    let mut player_with_most: Option<Seat> = None;
    let mut max_controlled = 0usize;
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let controlled = game
            .battlefield
            .iter()
            .copied()
            .filter(|&perm| {
                game.obj(perm).controller == p
                    && game.has_type(perm, CardType::Creature)
                    && game.has_subtype(perm, &chosen)
            })
            .count();
        if controlled > max_controlled {
            max_controlled = controlled;
            player_with_most = Some(p);
        } else if controlled == max_controlled {
            player_with_most = None;
        }
    }
    if player_with_most == Some(you) {
        let targets: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&perm| game.has_type(perm, CardType::Creature) && game.has_subtype(perm, &chosen))
            .collect();
        for perm in targets {
            if game.obj(perm).zone != Zone::Battlefield {
                continue;
            }
            let zcc = game.obj(perm).zcc;
            let before = game.obj(perm).controller;
            game.control_changes.push(crate::state::ControlChange {
                target: perm,
                zcc,
                to: you,
                before,
                until: crate::state::ControlUntil::Forever,
            });
        }
    }
    Some(())
}
