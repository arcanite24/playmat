//! Sea Troll: "{U}: Regenerate Sea Troll. Activate only if Sea Troll blocked or was blocked by a blue creature this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SeaTroll.SeaTrollCondition", cond)];

fn is_blue_creature(game: &Game, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature) && game.colors(id).contains(&Color::U)
}

fn cond(game: &Game, _you: Seat, src: ObjId) -> bool {
    let zcc = game.obj(src).zcc;
    game.watch.blocks.iter().any(|&(blocker, attacker)| {
        (blocker == (src, zcc) && is_blue_creature(game, attacker.0))
            || (attacker == (src, zcc) && is_blue_creature(game, blocker.0))
    })
}
