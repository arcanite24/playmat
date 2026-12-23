//! Spawnbroker: "When Spawnbroker enters, you may exchange control of target creature you control and target
//! creature with power less than or equal to that creature's power an opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "Spawnbroker.SpawnbrokerSecondTarget",
    "new TargetPermanent(StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE)",
    can_target,
)];

fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Obj(own)) = game.chosen_before.first() else {
        return true;
    };
    if *own == id || game.obj(*own).zone != Zone::Battlefield {
        return *own != id;
    }
    game.power_toughness(*own).0 >= game.power_toughness(id).0
}
