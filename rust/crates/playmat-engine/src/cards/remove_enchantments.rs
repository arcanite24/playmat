//! Remove Enchantments: "Return to your hand all enchantments you both own and control, all Auras you own attached
//! to permanents you control, and all Auras you own attached to attacking creatures your opponents control. Then
//! destroy all other enchantments you control, all other Auras attached to permanents you control, and all other
//! Auras attached to attacking creatures your opponents control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "RemoveEnchantments.AttachedToOpponentControlledAttackingCreaturePredicate",
    attached_to_opp_attacking_creature,
)];

/// Matches Auras attached to an attacking creature controlled by an opponent of `you`.
fn attached_to_opp_attacking_creature(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(attached_to) = game.attached(id) else {
        return false;
    };
    let perm = game.obj(attached_to);
    perm.zone == Zone::Battlefield
        && perm.controller != you
        && perm.attacking.is_some()
        && game.has_type(attached_to, CardType::Creature)
}
