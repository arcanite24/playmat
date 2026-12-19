//! Necron Monolith: "Flying, indestructible. Eternity Gate -- Whenever Necron Monolith attacks, mill three cards.
//! For each creature card milled this way, create a 2/2 black Necron Warrior artifact creature token. Crew 4."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NecronMonolith.NecronMonolithEffect", apply)
    .tokens(&["NecronWarriorToken"])];

/// Mills three cards from the controller's library, then creates a 2/2 black Necron Warrior token for each creature
/// card milled this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    let mut count = 0i32;
    for c in top {
        let is_creature = game.has_type(c, CardType::Creature);
        game.move_to(c, Zone::Graveyard);
        if is_creature {
            count += 1;
        }
    }
    if count > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
