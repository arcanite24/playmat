//! Cold Snap: "At the beginning of each player's upkeep, Cold Snap deals damage to that player equal to the number of
//! snow lands they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ColdSnap.ColdSnapDamageTargetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(seat) = cx.player(0) else {
        return Some(());
    };
    let damage = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == seat && game.has_type(p, CardType::Land) && game.is_snow(p))
        .count() as i32;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(seat), damage, false);
    }
    Some(())
}
