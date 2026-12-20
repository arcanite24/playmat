//! Planar Birth: "Return all basic land cards from all graveyards to the battlefield tapped under their owners'
//! control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlanarBirth.PlanarBirthEffect", apply)];

/// Returns every basic land card from all players' graveyards to the battlefield tapped under its owner's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut cards = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        for &c in &game.player(p).graveyard {
            if game.has_type(c, CardType::Land) && game.has_supertype(c, "BASIC") {
                cards.push(c);
            }
        }
    }
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            let owner = game.obj(c).owner;
            if !put_cards(game, d, owner, &[c], crate::card::PutCards::BattlefieldTapped) {
                return None;
            }
        }
    }
    Some(())
}
