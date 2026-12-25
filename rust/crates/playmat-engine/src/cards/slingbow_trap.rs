//! Slingbow Trap: "If a black creature with flying is attacking, you may pay {G} rather than pay
//! this spell's mana cost."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::condition("SlingbowTrap.SlingbowTrapCondition", cond)];

fn cond(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        !o.phased_out
            && game.has_type(id, CardType::Creature)
            && (o.attacking.is_some() || o.attacking_pw.is_some())
            && game.colors(id).contains(&Color::B)
            && game.has_ability(id, &AbilityDef::FlyingAbility)
    })
}
