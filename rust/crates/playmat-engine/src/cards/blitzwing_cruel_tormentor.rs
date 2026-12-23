//! Blitzwing, Cruel Tormentor: "At the beginning of your end step, target opponent loses life equal to the life that
//! player lost this turn. If no life is lost this way, convert Blitzwing."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BlitzwingCruelTormentor.BlitzwingCruelTormentorEffect", apply),
    Handler::effect("BlitzwingCruelTormentor.BlitzwingAdaptiveAssailantEffect", adaptive),
];

/// Target opponent loses life equal to the life they lost this turn; if no life is lost this way, transforms Blitzwing.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(opp) = cx.player(0) {
        let life_lost = game.player(opp).life_lost;
        if life_lost > 0 {
            let before = game.player(opp).life;
            lose_life(game, opp, life_lost);
            if game.player(opp).life < before {
                return Some(());
            }
        }
    }
    if cx.source_on_battlefield(game) {
        transform(game, cx.source_id());
    }
    Some(())
}

/// Chooses flying or indestructible at random and grants it until end of turn.
fn adaptive(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ab = if game.rng.next_boolean() {
        AbilityDef::FlyingAbility
    } else {
        AbilityDef::IndestructibleAbility
    };
    if cx.source_on_battlefield(game) {
        grant(game, cx.source_id(), &ab);
    }
    Some(())
}
