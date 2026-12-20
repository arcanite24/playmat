//! Papalymo Totolymo: "{4}, {T}, Sacrifice Papalymo Totolymo: Each opponent who lost life this turn sacrifices a
//! creature with the greatest power among creatures they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PapalymoTotolymo.PapalymoTotolymoEffect", apply)];

/// Has each opponent who lost life this turn choose a creature they control with the greatest power among creatures
/// they control, then sacrifices all chosen creatures.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut to_sacrifice = Vec::new();
    for i in 1..seats {
        let opp = (you + i) % seats;
        if game.player(opp).lost || game.player(opp).life_lost < 1 {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == opp && game.has_type(p, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let max_power = creatures.iter().map(|&p| game.power_toughness(p).0).max().unwrap_or(0);
        let eligible: Vec<ObjId> = creatures
            .into_iter()
            .filter(|&p| game.power_toughness(p).0 == max_power)
            .collect();
        if let Some(&chosen) = choose_cards(game, d, opp, &eligible, &eligible, 1, 1, &rule)?.first() {
            to_sacrifice.push(chosen);
        }
    }
    for p in to_sacrifice {
        if game.obj(p).zone == Zone::Battlefield {
            sacrifice(game, p);
        }
    }
    Some(())
}
