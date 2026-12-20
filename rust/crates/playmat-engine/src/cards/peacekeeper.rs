//! Peacekeeper: "At the beginning of your upkeep, sacrifice Peacekeeper unless you pay {1}{W}. Creatures can't attack."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "Peacekeeper.PeacekeeperCantAttackEffect",
    is_creature,
    &[Restrict::CantAttack(always)],
)];

/// `permanent.isCreature(game)` while Peacekeeper is on the battlefield
fn is_creature(game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(permanent).zone == Zone::Battlefield
        && game.has_type(permanent, CardType::Creature)
}

/// `canAttack` is false
fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
