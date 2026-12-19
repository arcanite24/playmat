//! Pact of the Serpent: "Choose a creature type. Target player draws X cards and loses X life, where X is the number
//! of creatures they control of the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PactOfTheSerpent.PactOfTheSerpentEffect", apply)];

/// Counts creatures the targeted player controls of the chosen creature type, then has that player draw that many
/// cards and lose that much life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let Some(chosen) = game.obj(src).chosen_type.clone() else { return Some(()) };
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| {
            game.obj(p).controller == target && game.has_type(p, CardType::Creature) && game.has_subtype(p, &chosen)
        })
        .count() as i32;
    if count > 0 {
        draw(game, target, count as usize);
        lose_life_by(game, target, count, Some(src), false);
    }
    Some(())
}
