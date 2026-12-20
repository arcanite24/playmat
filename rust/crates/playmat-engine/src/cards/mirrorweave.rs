//! Mirrorweave: "Each other creature becomes a copy of target nonlegendary creature until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mirrorweave.MirrorWeaveEffect", apply)];

/// Makes every other creature on the battlefield a copy of the targeted nonlegendary creature (or its LKI) until end
/// of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(from) = cx.obj(0) else {
        return Some(());
    };
    let copy = game.obj(from).copiable();
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != from && game.has_type(id, CardType::Creature))
        .collect();
    for to in others {
        become_copy_until_end_of_turn(game, to, copy.clone());
    }
    Some(())
}
