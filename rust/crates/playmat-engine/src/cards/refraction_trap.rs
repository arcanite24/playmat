//! Refraction Trap: "If an opponent cast a red instant or sorcery spell this turn, you may pay {W} rather than pay
//! Refraction Trap's mana cost." (`RefractionTrapCondition`)
//! Note: `RefractionTrapPreventDamageEffect` is skipped until `Handler::on_start` can preserve the spell's own
//! target alongside the chosen damage source.

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "RefractionTrap.RefractionTrapCondition",
    opponent_cast_red_instant_or_sorcery,
)];

fn opponent_cast_red_instant_or_sorcery(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.spells.iter().any(|s| {
        if s.caster == you {
            return false;
        }
        let types = &game.obj(s.card).def.types;
        (types.contains(&CardType::Instant) || types.contains(&CardType::Sorcery))
            && game.colors(s.card).contains(&Color::R)
    })
}
