//! Decoy Gambit: "For each opponent, choose up to one target creature that player controls, then return that creature
//! to its owner's hand unless its controller has you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DecoyGambit.DecoyGambitEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let perms: Vec<ObjId> = cx
        .legal
        .iter()
        .flat_map(|g| g.iter())
        .filter_map(|t| match t {
            Target::Obj(o) if game.obj(*o).zone == Zone::Battlefield => Some(*o),
            _ => None,
        })
        .collect();
    let mut to_hand: Vec<ObjId> = Vec::new();
    let mut draws: usize = 0;
    for perm in perms {
        let opp = game.obj(perm).controller;
        let msg = format!(
            "Have {} draw a card? If you don't, {} will be returned to its owner's hand.",
            log::player(controller),
            log::object(game, perm)
        );
        if choose_use(game, d, opp, &msg)? {
            if log::kept(game) {
                log::inform(
                    game,
                    format!("{} chose to have {} draw a card.", log::player(opp), log::player(controller)),
                );
            }
            draws += 1;
        } else {
            if log::kept(game) {
                log::inform(
                    game,
                    format!(
                        "{} chose to have their creature {} returned to their hand.",
                        log::player(opp),
                        log::object(game, perm)
                    ),
                );
            }
            to_hand.push(perm);
        }
    }
    if draws > 0 {
        dredge_or_draw(game, d, controller, draws);
    }
    for perm in to_hand {
        if game.obj(perm).zone == Zone::Battlefield {
            game.move_to(perm, Zone::Hand);
        }
    }
    Some(())
}
