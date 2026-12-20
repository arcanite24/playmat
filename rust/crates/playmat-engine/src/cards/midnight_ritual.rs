//! Midnight Ritual: "Exile X target creature cards from your graveyard. For each creature card exiled this way, create
//! a 2/2 black Zombie creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MidnightRitual.MidnightRitualEffect", apply).tokens(&["ZombieToken"])];

/// Exiles the targeted creature cards from your graveyard and creates that many 2/2 black Zombie tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let targets = cx.objs(0);
    let mut exiled = 0i32;
    for c in targets {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
            exiled += 1;
        }
    }
    if exiled > 0 {
        cx.create_tokens(game, d, token, exiled);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
