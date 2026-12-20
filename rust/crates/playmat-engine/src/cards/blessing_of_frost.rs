//! Blessing of Frost: "Distribute X +1/+1 counters among any number of creatures you control, where X is the amount
//! of {S} spent to cast this spell. Then draw a card for each creature you control with power 4 or greater."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlessingOfFrost.BlessingOfFrostEffect", apply)];

/// Distributes `snow_spent` +1/+1 counters among any number of creatures you control (not targeted), runs
/// state-based actions (`game.processAction()`), then draws a card for each creature you control with power 4 or
/// greater.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let snow = game.obj(cx.source_id()).snow_spent as i32;
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    if snow > 0 && !creatures.is_empty() {
        let n = creatures.len();
        let mut defaults = vec![0; n];
        defaults[0] = snow;
        let ranges = vec![(0, snow); n];
        let amounts = multi_amount(game, d, you, defaults, ranges, (snow, snow), (Some(cx.source_id()), creatures.clone()))?;
        for (creature, amount) in creatures.into_iter().zip(amounts) {
            if amount > 0 {
                add_counters_by(game, creature, "+1/+1", amount, Some(you));
            }
        }
    }
    state_based_actions(game);
    let draw_count = game
        .battlefield
        .iter()
        .filter(|&&id| {
            game.obj(id).controller == you
                && game.has_type(id, CardType::Creature)
                && game.power_toughness(id).0 >= 4
        })
        .count();
    if draw_count > 0 {
        draw(game, you, draw_count);
    }
    Some(())
}
