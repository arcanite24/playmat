//! Karma: "At the beginning of each player's upkeep, Karma deals damage to that player equal to the number of Swamps
//! they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Karma.KarmaDamageTargetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let damage = game
        .battlefield
        .iter()
        .filter(|&&p| {
            game.obj(p).controller == player
                && game.has_type(p, CardType::Land)
                && game.has_subtype(p, "Swamp")
        })
        .count() as i32;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), damage, false);
    }
    Some(())
}
