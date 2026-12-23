//! Role Reversal: "Exchange control of two target permanents that share a permanent type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "RoleReversal.TargetPermanentsThatShareCardType",
    "new TargetPermanent(2, 2, StaticFilters.FILTER_PERMANENT, false)",
    shares_card_type,
)];

const TYPES: &[CardType] = &[
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Kindred,
    CardType::Land,
    CardType::Planeswalker,
];

fn shares_card_type(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    let Some(first) = game.chosen_before.iter().find_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None })
    else {
        return true;
    };
    TYPES.iter().any(|&t| game.has_type(first, t) && game.has_type(id, t))
}
