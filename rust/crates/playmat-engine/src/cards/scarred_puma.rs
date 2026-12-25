//! Scarred Puma: "Scarred Puma can't attack unless a black or green creature also attacks."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "ScarredPuma.ScarredPumaEffect",
    applies,
    &[Restrict::CantAttackCheckAfter(cant_attack_after)],
)];

/// Applies to Scarred Puma itself; checked after attackers are declared (`canAttackCheckAfter`).
fn applies(_game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    permanent == cx.source
}

fn cant_attack_after(game: &Game, cx: &StaticCx, _attacker: ObjId, attackers: &[ObjId]) -> bool {
    !attackers.iter().any(|&o| {
        if o == cx.source || game.obj(o).phased_out || !game.has_type(o, CardType::Creature) {
            return false;
        }
        let colors = game.colors(o);
        colors.contains(&crate::card::Color::B) || colors.contains(&crate::card::Color::G)
    })
}
