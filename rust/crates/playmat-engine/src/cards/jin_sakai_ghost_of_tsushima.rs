//! Jin Sakai, Ghost of Tsushima: "Whenever a creature you control attacks a player, if no other creatures are
//! attacking that player, choose one: Standoff (It gains double strike until end of turn) or Ghost (It can't be
//! blocked this turn)."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "JinSakaiGhostOfTsushima.JinSakaiGhostOfTsushimaTriggeredAbility",
    "new AttacksAllTriggeredAbility(new GainAbilityTargetEffect(DoubleStrikeAbility.getInstance()), false, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.PERMANENT, false)",
    only_attacker_at_player,
)];

fn only_attacker_at_player(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    if o.controller != item.controller {
        return false;
    }
    let Some(defender) = o.attacking else {
        return false;
    };
    if o.attacking_pw.is_some() {
        return false;
    }
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let co = game.obj(id);
            co.attacking == Some(defender) && co.attacking_pw.is_none()
        })
        .count();
    count == 1
}
