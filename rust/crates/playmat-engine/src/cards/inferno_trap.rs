//! Inferno Trap: "If you've been dealt damage by two or more creatures this turn, you may pay {R} rather than pay
//! this spell's mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("InfernoTrap.InfernoTrapCondition", check)];

/// True if two or more distinct creatures dealt damage to `you` this turn.
fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut seen: Vec<(ObjId, u32)> = Vec::new();
    for d in &game.watch.damage {
        if d.to != Target::Player(you) || d.amount <= 0 {
            continue;
        }
        let o = game.obj(d.source);
        let is_creature = if o.zone == Zone::Battlefield && o.zcc == d.source_zcc {
            game.has_type(d.source, CardType::Creature)
        } else {
            o.def.is(CardType::Creature)
        };
        if is_creature {
            let key = (d.source, d.source_zcc);
            if !seen.contains(&key) {
                seen.push(key);
            }
        }
    }
    seen.len() >= 2
}
