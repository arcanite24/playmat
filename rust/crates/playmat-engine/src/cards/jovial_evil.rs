//! Jovial Evil: "Jovial Evil deals X damage to target opponent, where X is twice the number of white creatures that
//! player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JovialEvil.JovialEvilEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| {
            game.obj(p).controller == opponent
                && game.has_type(p, CardType::Creature)
                && game.colors(p).contains(&Color::W)
        })
        .count() as i32;
    if count > 0 {
        deal_damage(game, cx.source_id(), Target::Player(opponent), count * 2, false);
    }
    Some(())
}
