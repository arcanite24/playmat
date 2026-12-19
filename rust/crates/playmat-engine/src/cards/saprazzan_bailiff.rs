//! Saprazzan Bailiff: "When Saprazzan Bailiff enters, exile all artifact and enchantment cards from all graveyards.
//! When Saprazzan Bailiff leaves the battlefield, return all artifact and enchantment cards from all graveyards to
//! their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SaprazzanBailiff.SaprazzanBailiffEffect", apply)];

/// Exiles every artifact and enchantment card from every player's graveyard, in seat order starting from controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let seat = (you + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        let to_exile: Vec<ObjId> = game
            .player(seat)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.has_type(c, CardType::Artifact) || game.has_type(c, CardType::Enchantment))
            .collect();
        for c in to_exile {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Exile);
            }
        }
    }
    Some(())
}
