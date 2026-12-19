//! Clement, the Worrywort: "Vigilance. Whenever Clement, the Worrywort or another creature you control enters,
//! return up to one target creature you control with lesser mana value to its owner's hand. Frogs you control have
//! '{T}: Add {G} or {U}. Spend this mana only to cast a creature spell.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("ClementTheWorrywort.ClementTheWorrywortPredicate", lesser_mv),
    Handler::spend("ClementTheWorrywort.ClementTheWorrywortManaBuilder", spend_creature_spell),
];

/// Matches a permanent whose mana value is strictly less than that of the creature that just entered for this
/// triggered ability (`permanentEnteringBattlefield`).
fn lesser_mv(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let entering = if game.targeting_trigger {
        game.stack.last().and_then(|item| item.entering)
    } else {
        game.resolving_item.as_ref().and_then(|item| item.entering)
    };
    let Some(entering) = entering else { return false };
    game.obj(id).def.mana_value() < game.obj(entering).def.mana_value()
}

/// Allows spending the mana only to cast a creature spell (`CreatureCastManaCondition`).
fn spend_creature_spell(game: &Game, cx: &SpendCx) -> bool {
    cx.spell() && game.has_type(cx.on, CardType::Creature)
}
