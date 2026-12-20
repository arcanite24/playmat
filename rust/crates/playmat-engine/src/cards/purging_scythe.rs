//! Purging Scythe: "At the beginning of your upkeep, Purging Scythe deals 2 damage to the creature with the least
//! toughness. If two or more creatures are tied for least toughness, you choose one of them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PurgingScythe.PurgingScytheEffect", apply)];

/// Deals 2 damage to the creature with the least toughness, letting the controller choose among ties.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield && !game.lookback.contains(&src) {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
        .collect();
    let Some(least) = creatures.iter().map(|&id| game.power_toughness(id).1).min() else {
        return Some(());
    };
    let tied: Vec<ObjId> = creatures.into_iter().filter(|&id| game.power_toughness(id).1 == least).collect();
    let target = if tied.len() == 1 {
        Some(tied[0])
    } else {
        let rule = item_rule(game, cx.item);
        choose_cards(game, d, you, &tied, &tied, 1, 1, &rule)?.first().copied()
    };
    if let Some(t) = target {
        if log::kept(game) {
            let line = format!("{} chosen creature: {}", game.obj(src).def.name, game.obj(t).def.name);
            log::inform(game, line);
        }
        deal_damage(game, src, Target::Obj(t), 2, false);
    }
    Some(())
}
