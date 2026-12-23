//! Wall of Caltrops: "Whenever Wall of Caltrops blocks a creature, if at least one other Wall creature is blocking
//! that creature and no non-Wall creatures are blocking that creature, Wall of Caltrops gains banding until end of
//! turn." (`WallOfCaltropsAbility`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "WallOfCaltrops.WallOfCaltropsAbility",
    "new BlocksCreatureTriggeredAbility(new GainAbilitySourceEffect(BandingAbility.getInstance(), Duration.EndOfTurn))",
    blocks_with_only_walls,
)];

fn blocks_with_only_walls(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let src = item.card;
    let src_obj = game.obj(src);
    if src_obj.zone != Zone::Battlefield || src_obj.blocking.is_empty() {
        return false;
    }
    for &attacker in &src_obj.blocking {
        let att_obj = game.obj(attacker);
        if att_obj.zone != Zone::Battlefield || !game.has_type(attacker, CardType::Creature) {
            continue;
        }
        let blockers: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&b| game.obj(b).blocking.contains(&attacker))
            .collect();
        if blockers.len() > 1
            && blockers.contains(&src)
            && blockers.iter().all(|&b| game.has_type(b, CardType::Creature) && game.has_subtype(b, "Wall"))
        {
            return true;
        }
    }
    false
}
