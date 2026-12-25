//! Gauntlets of Chaos: "{5}, Sacrifice Gauntlets of Chaos: Exchange control of target artifact, creature, or land
//! you control and target permanent an opponent controls that shares one of those types with it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::target(
        "GauntletsOfChaos.GauntletsOfChaosFirstTarget",
        "new TargetControlledPermanent(new FilterPermanent(\"artifact, creature, or land you control\"))",
        first_target,
    ),
    Handler::target(
        "GauntletsOfChaos.GauntletsOfChaosSecondTarget",
        "new TargetPermanent(StaticFilters.FILTER_OPPONENTS_PERMANENT)",
        second_target,
    ),
];

const SHARED_TYPES: &[CardType] = &[CardType::Artifact, CardType::Creature, CardType::Land];

fn first_target(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || o.controller != you || o.phased_out {
        return false;
    }
    let my_types: Vec<CardType> = SHARED_TYPES.iter().copied().filter(|&t| game.has_type(id, t)).collect();
    if my_types.is_empty() {
        return false;
    }
    game.battlefield.iter().any(|&other| {
        let p = game.obj(other);
        p.controller != you && !p.phased_out && my_types.iter().any(|&t| game.has_type(other, t))
    })
}

fn second_target(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || o.controller == you || o.phased_out {
        return false;
    }
    let Some(first) = game.chosen_before.iter().find_map(|t| if let Target::Obj(x) = t { Some(*x) } else { None })
    else {
        return true;
    };
    if first == id {
        return false;
    }
    SHARED_TYPES.iter().any(|&t| game.has_type(first, t) && game.has_type(id, t))
}
