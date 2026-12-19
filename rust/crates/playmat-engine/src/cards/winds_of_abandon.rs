//! Winds of Abandon: "Exile target creature you don't control. For each creature exiled this way, its controller
//! searches their library for a basic land card. Those players put those cards onto the battlefield tapped, then
//! shuffle. Overload {4}{W}{W}"

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("WindsOfAbandon.WindsOfAbandonEffect", apply)];

/// Exiles the targeted creatures (or all creatures you don't control when overloaded). For each creature exiled
/// this way, its controller searches their library for a basic land card, puts them onto the battlefield tapped,
/// and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut player_amounts: Vec<(Seat, usize)> = Vec::new();
    let mut to_exile = Vec::new();
    for id in cx.objs(0) {
        if game.obj(id).zone == Zone::Battlefield {
            let ctrl = game.obj(id).controller;
            if let Some((_, count)) = player_amounts.iter_mut().find(|(p, _)| *p == ctrl) {
                *count += 1;
            } else {
                player_amounts.push((ctrl, 1));
            }
            to_exile.push(id);
        }
    }
    let mut moved_any = false;
    for id in to_exile {
        let zcc = game.obj(id).zcc;
        game.move_to(id, Zone::Exile);
        if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != zcc {
            moved_any = true;
        }
    }
    if !moved_any {
        return Some(());
    }
    let filter = Filter::of(vec![Pred::Supertype { s: "BASIC".into() }, Pred::Type { t: CardType::Land }]);
    for (player, amount) in player_amounts {
        if game.player(player).lost {
            continue;
        }
        let found = search_library(game, d, player, &filter, 0, amount, cx.source_id())?;
        for c in found {
            if game.obj(c).zone == Zone::Library {
                enter_battlefield(game, d, c, player, false);
                if d.stopped() {
                    return None;
                }
                if game.obj(c).zone == Zone::Battlefield {
                    game.obj_mut(c).tapped = true;
                }
            }
        }
        let mut library = std::mem::take(&mut game.player_mut(player).library);
        game.rng.shuffle(&mut library);
        game.player_mut(player).library = library;
    }
    Some(())
}
