//! Tangle: "Prevent all combat damage that would be dealt this turn. Each attacking creature doesn't untap during
//! its controller's next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Tangle.TangleEffect", apply)];

/// Marks every currently attacking creature so it skips its controller's next untap step.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let attacking: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && game.obj(o).attacking.is_some())
        .collect();
    for o in attacking {
        let zcc = game.obj(o).zcc;
        if !game.skip_next_untap.contains(&(o, zcc)) {
            game.skip_next_untap.push((o, zcc));
        }
    }
    Some(())
}
