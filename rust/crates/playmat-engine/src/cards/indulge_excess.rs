//! Indulge // Excess: "Indulge: Whenever a creature you control attacks this turn, create a 1/1 green and white
//! Citizen creature token that's tapped and attacking. Excess: Aftermath. Create a Treasure token for each creature
//! you controlled that dealt combat damage to a player this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "IndulgeExcess.IndulgeTriggeredAbility",
        "new AttacksAllTriggeredAbility(new CreateTokenEffect(new CitizenGreenWhiteToken(), 1, true, true), false, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.NONE, false)",
        controlled_attacker,
    ),
    Handler::value("IndulgeExcess.ExcessValue", combat_damaging_creatures),
];

fn controlled_attacker(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return true;
    };
    game.obj(attacker).controller == item.controller
}

fn combat_damaging_creatures(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut seen: Vec<(ObjId, u32)> = Vec::new();
    for d in &game.watch.damage {
        if !d.combat || d.source_controller != you {
            continue;
        }
        if !matches!(d.to, Target::Player(_)) {
            continue;
        }
        let key = (d.source, d.source_zcc);
        if !seen.contains(&key) {
            seen.push(key);
        }
    }
    seen.len() as i32
}
