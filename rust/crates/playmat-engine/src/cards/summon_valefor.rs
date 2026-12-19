//! Summon: Valefor: "I - Sonic Wings -- Each opponent chooses a creature with the greatest mana value among creatures
//! they control. Return those creatures to their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SummonValefor.SummonValeforEffect", apply)];

/// Has each opponent choose one of the creatures they control with the greatest mana value, then returns all chosen
/// creatures to their owners' hands.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut chosen_all: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(you) {
        if game.player(opp).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let max_mv = creatures.iter().map(|&p| game.obj(p).def.mana_value()).max().unwrap_or(0);
        let candidates: Vec<ObjId> =
            creatures.into_iter().filter(|&p| game.obj(p).def.mana_value() == max_mv).collect();
        let picked =
            choose_cards(game, d, opp, &candidates, &candidates, 1, 1, "creature you control with the greatest mana value")?;
        for id in picked {
            if !chosen_all.contains(&id) {
                chosen_all.push(id);
            }
        }
    }
    for p in chosen_all {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Hand);
        }
    }
    Some(())
}
