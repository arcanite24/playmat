//! Thieves' Auction: "Exile all nontoken permanents. Starting with you, each player chooses one of the exiled cards
//! and puts it onto the battlefield tapped under their control. Repeat this process until all cards exiled this way
//! have been chosen."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThievesAuction.ThievesAuctionEffect", apply)];

/// Exiles all nontoken permanents, then starting with the controller cycles through living players having each pick
/// one of those exiled cards to put onto the battlefield tapped under their control until none remain.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let to_exile: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).token)
        .collect();
    for p in &to_exile {
        if game.obj(*p).zone == Zone::Battlefield {
            game.move_to(*p, Zone::Exile);
        }
    }
    let mut exiled: Vec<ObjId> = to_exile
        .into_iter()
        .filter(|&o| game.obj(o).zone == Zone::Exile && !game.obj(o).token)
        .collect();
    if exiled.is_empty() {
        return Some(());
    }
    let mut k = 0usize;
    let seats = game.seats();
    while !exiled.is_empty() {
        let p = (you + k) % seats;
        k += 1;
        if game.player(p).lost {
            continue;
        }
        let chosen = choose_cards(game, d, p, &exiled, &exiled, 1, 1, "exiled card")?;
        let Some(&card) = chosen.first() else {
            break;
        };
        if game.obj(card).zone == Zone::Exile && !put_cards(game, d, p, &[card], crate::card::PutCards::BattlefieldTapped)
        {
            return None;
        }
        exiled.retain(|&c| c != card);
    }
    Some(())
}
