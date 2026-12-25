//! Winds of Abandon: "Exile target creature you don't control. For each creature exiled this way, its controller
//! searches their library for a basic land card. Those players put those cards onto the battlefield tapped, then
//! shuffle. Overload {4}{W}{W}"

use super::*;
use crate::card::{Filter, Pred, PutCards};

pub const HANDLERS: &[Handler] = &[Handler::effect("WindsOfAbandon.WindsOfAbandonEffect", apply)];

/// Exiles the targeted creatures (or all creatures you don't control when overloaded). For each creature exiled
/// this way, its controller searches their library for a basic land card, puts them onto the battlefield tapped,
/// and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut to_exile: Vec<(ObjId, Seat, u32)> = Vec::new();
    for id in cx.objs(0) {
        let o = game.obj(id);
        if o.zone == Zone::Battlefield {
            to_exile.push((id, o.controller, o.zcc));
        }
    }
    for &(id, _, _) in &to_exile {
        game.move_to(id, Zone::Exile);
    }
    let mut player_amounts: Vec<(Seat, usize)> = Vec::new();
    for (id, ctrl, zcc) in to_exile {
        if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != zcc {
            if let Some((_, count)) = player_amounts.iter_mut().find(|(p, _)| *p == ctrl) {
                *count += 1;
            } else {
                player_amounts.push((ctrl, 1));
            }
        }
    }
    if player_amounts.is_empty() {
        return Some(());
    }
    let filter = Filter::of(vec![Pred::Supertype { s: "BASIC".into() }, Pred::Type { t: CardType::Land }]);
    for (player, amount) in player_amounts {
        if game.player(player).lost {
            continue;
        }
        let found = search_library(game, d, player, &filter, 0, amount, cx.source_id())?;
        if !found.is_empty() && !put_cards(game, d, player, &found, PutCards::BattlefieldTapped) {
            return None;
        }
        let mut library = std::mem::take(&mut game.player_mut(player).library);
        game.rng.shuffle(&mut library);
        game.player_mut(player).library = library;
    }
    Some(())
}
