//! Drop of Honey: "At the beginning of your upkeep, destroy the creature with the least power. It can't be
//! regenerated. If two or more creatures are tied for least power, you choose one of them. When there are no
//! creatures on the battlefield, sacrifice Drop of Honey."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DropOfHoney.DropOfHoneyEffect", apply),
    Handler::trigger(
        "DropOfHoney.DropOfHoneyStateTriggeredAbility",
        "StateTriggeredAbility",
        no_creatures,
    ),
];

fn no_creatures(game: &Game, _item: &StackItem) -> bool {
    game.battlefield.iter().all(|&id| !game.has_type(id, CardType::Creature))
}

/// Destroys the creature with the least power (no regeneration), letting the controller choose among ties.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut least_power = i32::MAX;
    let mut tied: Vec<ObjId> = Vec::new();
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.has_type(p, CardType::Creature)).collect();
    for p in creatures {
        let power = game.power_toughness(p).0;
        if power < least_power {
            least_power = power;
            tied.clear();
            tied.push(p);
        } else if power == least_power {
            tied.push(p);
        }
    }
    let chosen = match tied.len() {
        0 => None,
        1 => Some(tied[0]),
        _ => {
            let rule = item_rule(game, cx.item);
            choose_cards(game, d, you, &tied, &tied, 1, 1, &rule)?.first().copied()
        }
    };
    if let Some(target) = chosen {
        if game.obj(target).zone == Zone::Battlefield {
            if log::kept(game) {
                let line = format!("{} chosen creature: {}", game.obj(src).name(), game.obj(target).name());
                log::inform(game, line);
            }
            destroy_with(game, target, false);
        }
    }
    Some(())
}
