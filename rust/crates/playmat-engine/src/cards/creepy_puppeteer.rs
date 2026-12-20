//! Creepy Puppeteer: "Whenever Creepy Puppeteer attacks, if you attacked with exactly one other creature this combat,
//! you may have that creature's base power and toughness become 4/3 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CreepyPuppeteer.CreepyPuppeteerTriggeredAbility",
    "new AttacksWithCreaturesTriggeredAbility(Zone.BATTLEFIELD, new SetBasePowerToughnessTargetEffect(4, 3, Duration.EndOfTurn), 1, StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE, true, true)",
    attacked_with_one_other,
)];

/// `DECLARED_ATTACKERS` with exactly two attackers, this among them; the base trigger's `FILTER_CONTROLLED_ANOTHER_CREATURE`
/// target pointer captures the other attacker. Java checks this only as it triggers, so it holds on resolution.
fn attacked_with_one_other(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let all: Vec<ObjId> = game.battlefield.iter().copied().filter(|o| game.obj(*o).attacking.is_some()).collect();
    all.len() == 2 && all.contains(&item.card)
}
