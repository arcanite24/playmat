//! Ludevic, Necro-Alchemist: "At the beginning of each player's end step, that player may draw a card if a player
//! other than you lost life this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LudevicNecroAlchemist.LudevicNecroAlchemistEffect", apply)];

/// Checks on resolution whether any player other than Ludevic's controller lost life this turn; if so, offers the
/// active player a card draw.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let other_lost_life = (0..game.seats()).any(|p| p != you && game.player(p).life_lost > 0);
    if !other_lost_life {
        return Some(());
    }
    let Some(active) = cx.player(0).or(game.active) else {
        return Some(());
    };
    if choose_use(game, d, active, "Draw a card?")? {
        draw(game, active, 1);
    }
    Some(())
}
