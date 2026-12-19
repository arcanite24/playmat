//! Chaos Mutation: "Exile any number of target creatures controlled by different players. For each creature exiled
//! this way, its controller reveals cards from the top of their library until they reveal a creature card, puts
//! that card onto the battlefield, then puts the rest on the bottom of their library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChaosMutation.ChaosMutationEffect", apply),
    Handler::target(
        "ChaosMutation.ChaosMutationTarget",
        "new TargetPermanent(0, Integer.MAX_VALUE, new FilterCreaturePermanent(\"creatures controlled by different players\"), false)",
        different_controller,
    ),
];

/// Allows targeting only if no other already-chosen target is controlled by the same player.
fn different_controller(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    if game.obj(id).zone != Zone::Battlefield {
        return false;
    }
    let ctrl = game.obj(id).controller;
    !game.chosen_before.iter().any(|t| {
        if let Target::Obj(o) = t {
            *o != id && game.obj(*o).zone == Zone::Battlefield && game.obj(*o).controller == ctrl
        } else {
            false
        }
    })
}

/// Exiles the targeted creatures, then each controller reveals until a creature card, puts it onto the
/// battlefield, and puts the remaining revealed cards on the bottom of their library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let perms: Vec<ObjId> =
        cx.objs(0).into_iter().filter(|&p| game.obj(p).zone == Zone::Battlefield).collect();
    if perms.is_empty() {
        return Some(());
    }
    let players: Vec<Seat> = perms.iter().map(|&p| game.obj(p).controller).collect();
    for p in perms {
        game.move_to(p, Zone::Exile);
    }
    state_based_actions(game);
    for seat in players {
        let library = game.player(seat).library.clone();
        let mut revealed = Vec::new();
        let mut found = None;
        for card in library {
            revealed.push(card);
            if game.has_type(card, CardType::Creature) {
                found = Some(card);
                break;
            }
        }
        if let Some(card) = found {
            enter_battlefield(game, d, card, seat, false);
            if d.stopped() {
                return None;
            }
        }
        let rest: Vec<ObjId> =
            revealed.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
        if !rest.is_empty() && !put_on_library(game, d, seat, &rest, false, false) {
            return None;
        }
    }
    Some(())
}
