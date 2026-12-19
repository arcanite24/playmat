//! Moonmist: "Transform all Humans. Prevent all combat damage that would be dealt this turn by creatures other than
//! Werewolves and Wolves."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Moonmist.MoonmistEffect", apply)];

/// Transforms all Human creatures on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let humans: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Creature) && game.has_subtype(o, "Human"))
        .collect();
    for h in humans {
        transform(game, h);
    }
    Some(())
}
