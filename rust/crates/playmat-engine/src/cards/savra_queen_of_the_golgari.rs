//! Savra, Queen of the Golgari: "Whenever you sacrifice a black creature, you may pay 2 life. If you do, each other
//! player sacrifices a creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SavraQueenOfTheGolgari.SavraSacrificeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut to_sac: Vec<ObjId> = Vec::new();
    for offset in 1..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
        to_sac.extend(chosen);
    }
    for id in to_sac {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
        }
    }
    Some(())
}
