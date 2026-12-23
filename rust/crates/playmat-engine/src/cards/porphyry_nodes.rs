//! Porphyry Nodes: "At the beginning of your upkeep, destroy the creature with the least power. It can't be
//! regenerated. If two or more creatures are tied for least power, you choose one of them."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PorphyryNodes.PorphyryNodesEffect", apply),
    Handler::trigger(
        "PorphyryNodes.PorphyryNodesStateTriggeredAbility",
        "new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_PERMANENT_CREATURE, ComparisonType.EQUAL_TO, 0, new SacrificeSourceEffect())",
        no_creatures,
    ),
];

/// Matches `PorphyryNodesStateTriggeredAbility.checkTrigger`: there are no creatures on the battlefield.
fn no_creatures(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.battlefield.iter().all(|id| !game.has_type(*id, CardType::Creature))
}

/// Destroys (no regeneration) the creature with the least power on the battlefield; chooses among ties.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.has_type(*id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let mut least_power = i32::MAX;
    let mut tied: Vec<ObjId> = Vec::new();
    for id in creatures {
        let p = game.power_toughness(id).0;
        if p < least_power {
            least_power = p;
            tied.clear();
            tied.push(id);
        } else if p == least_power {
            tied.push(id);
        }
    }
    let to_destroy = if tied.len() > 1 {
        let chosen = choose_cards(game, d, controller, &tied, &tied, 1, 1, "one of the creatures with the least power")?;
        chosen.first().copied()
    } else {
        tied.first().copied()
    };
    if let Some(id) = to_destroy {
        if game.obj(id).zone == Zone::Battlefield {
            log::inform(game, format!("{} chosen creature: {}", game.obj(cx.source_id()).name(), log::object(game, id)));
            destroy_with(game, id, false);
        }
    }
    Some(())
}
