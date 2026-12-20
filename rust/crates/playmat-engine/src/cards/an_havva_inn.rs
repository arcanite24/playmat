//! An-Havva Inn: "You gain X plus 1 life, where X is the number of green creatures on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AnHavvaInn.AnHavvaInnEffect", apply)];

/// Gains life equal to one plus the number of green creatures on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let green_creatures = game
        .battlefield
        .iter()
        .filter(|o| game.has_type(**o, CardType::Creature) && game.colors(**o).contains(&Color::G))
        .count() as i32;
    gain_life(game, cx.controller(), green_creatures + 1);
    Some(())
}
