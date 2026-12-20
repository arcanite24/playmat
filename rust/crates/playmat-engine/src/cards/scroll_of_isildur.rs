//! Scroll of Isildur (Chapter III): "Draw a card for each tapped creature target opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScrollOfIsildur.ScrollOfIsildurEffect", apply)];

/// Draws a card for each tapped creature controlled by the targeted opponent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let count = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == opponent && game.obj(o).tapped && game.has_type(o, CardType::Creature))
        .count();
    if count > 0 {
        draw(game, you, count);
    }
    Some(())
}
