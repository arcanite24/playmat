//! Plasma Caster: "Pay {E}{E}: Choose target creature that's blocking equipped creature. Flip a coin. If you win
//! the flip, exile the chosen creature. Otherwise, Plasma Caster deals 1 damage to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("PlasmaCaster.PlasmaCasterPredicate", check)];

fn check(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let eq = game.obj(src);
    if eq.zone != Zone::Battlefield {
        return false;
    }
    let Some((equipped, zcc)) = eq.attached_to else { return false };
    if game.obj(equipped).zone != Zone::Battlefield || game.obj(equipped).zcc != zcc {
        return false;
    }
    let id_zcc = game.obj(id).zcc;
    game.obj(id).blocking.contains(&equipped)
        || game.watch.blocks.iter().any(|&((b, zb), (a, za))| {
            (b == id && zb == id_zcc && a == equipped && za == zcc)
                || (a == id && za == id_zcc && b == equipped && zb == zcc)
        })
}
