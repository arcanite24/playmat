//! `DidNotAttackThisTurnEnchantedCondition`: the permanent this Aura is attached to is on the
//! battlefield and did not attack this turn (Aggression, Insubordination).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("DidNotAttackThisTurnEnchantedCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let aura = game.obj(source);
    let attached = if aura.zone == Zone::Battlefield {
        if aura.phased_out {
            return false;
        }
        aura.attached_to
    } else {
        aura.lki_attached_to
    };
    let Some((to, zcc)) = attached else { return false };
    let enchanted = game.obj(to);
    if enchanted.zone != Zone::Battlefield || enchanted.phased_out || enchanted.zcc != zcc {
        return false;
    }
    !game.attacked_this_turn.contains(&(to, zcc))
}
