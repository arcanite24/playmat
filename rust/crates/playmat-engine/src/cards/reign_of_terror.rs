//! Reign of Terror: "Destroy all green creatures or all white creatures. They can't be regenerated. You lose 2 life
//! for each creature that died this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReignOfTerror.ReignOfTerrorEffect", apply)];

/// Asks green or white, destroys all creatures of that color (no regeneration), and makes you lose 2 life for each
/// creature that died this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let green = choose_use(game, d, you, "Destroy all green creatures or all white creatures?")?;
    let color = if green { Color::G } else { Color::W };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature) && game.colors(p).contains(&color))
        .collect();
    let mut died = 0i32;
    for perm in creatures {
        let before_zcc = game.obj(perm).zcc;
        destroy_with(game, perm, false);
        if game.obj(perm).zone == Zone::Graveyard && game.obj(perm).zcc != before_zcc {
            died += 1;
        }
    }
    if died > 0 {
        lose_life_by(game, you, 2 * died, Some(cx.source_id()), false);
    }
    Some(())
}
