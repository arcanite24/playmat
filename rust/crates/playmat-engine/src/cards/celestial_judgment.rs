//! Celestial Judgment: "For each different power among creatures on the battlefield, choose a creature with that
//! power. Destroy each creature not chosen this way."

use super::*;
use std::collections::BTreeMap;

pub const HANDLERS: &[Handler] = &[Handler::effect("CelestialJudgment.CelestialJudgmentEffect", apply)];

/// Groups creatures on the battlefield by power (sorted ascending for deterministic prompting), lets the controller
/// save one creature of each power, and destroys every creature not chosen.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, crate::card::CardType::Creature))
        .collect();
    let mut by_power: BTreeMap<i32, Vec<ObjId>> = BTreeMap::new();
    for &p in &creatures {
        by_power.entry(game.power_toughness(p).0).or_default().push(p);
    }
    let mut to_keep: Vec<ObjId> = Vec::new();
    for (power, group) in by_power {
        if group.len() == 1 {
            to_keep.push(group[0]);
            continue;
        }
        let msg = format!("Choose a creature with power {power} to save");
        game.set_card_prompt(&msg, &group);
        let picked = choose_cards(game, d, controller, &group, &group, 1, 1, "");
        game.card_prompt = None;
        let picked = picked?;
        if let Some(&id) = picked.first() {
            to_keep.push(id);
        }
    }
    for p in creatures {
        if !to_keep.contains(&p) && game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    Some(())
}
