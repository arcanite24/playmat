//! Magmatic Galleon: "Whenever one or more creatures your opponents control are dealt excess noncombat damage,
//! create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MagmaticGalleon.MagmaticGalleonTriggeredAbility",
    "new DealtDamageAnyTriggeredAbility(new CreateTokenEffect(new TreasureToken()), StaticFilters.FILTER_PERMANENT, SetTargetPointer.PERMANENT, false)",
    excess_noncombat_to_opp_creature,
)];

fn excess_noncombat_to_opp_creature(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(&Target::Obj(damaged)) = item.targets.first().and_then(|ts| ts.first()) else {
        return false;
    };
    let Some(&damaged_zcc) = item.target_zcc.first().and_then(|zs| zs.first()) else {
        return false;
    };
    let o = game.obj(damaged);
    if o.controller == item.controller || !game.has_type(damaged, CardType::Creature) {
        return false;
    }
    let target = Target::Obj(damaged);
    game.watch
        .damage
        .iter()
        .any(|d| d.to == target && d.to_zcc == damaged_zcc && !d.combat && d.excess >= 1)
}
