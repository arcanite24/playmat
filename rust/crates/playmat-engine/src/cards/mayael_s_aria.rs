//! Mayael's Aria: "At the beginning of your upkeep, put a +1/+1 counter on each creature you control if you control
//! a creature with power 5 or greater. Then you gain 10 life if you control a creature with power 10 or greater.
//! Then you win the game if you control a creature with power 20 or greater."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MayaelsAria.MayaelsAriaEffect", apply)];

/// Checks active creatures controlled by `you` in three sequential steps: >= 5 power adds +1/+1 counters to all
/// your creatures, >= 10 power gains 10 life, and >= 20 power wins the game.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let has_power_at_least = |game: &Game, min: i32| -> bool {
        game.battlefield.iter().copied().any(|id| {
            let o = game.obj(id);
            !o.phased_out
                && o.controller == you
                && game.has_type(id, CardType::Creature)
                && game.power_toughness(id).0 >= min
        })
    };
    if has_power_at_least(game, 5) {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                !o.phased_out && o.controller == you && game.has_type(id, CardType::Creature)
            })
            .collect();
        for id in creatures {
            if game.obj(id).zone == Zone::Battlefield {
                put_counters(game, id, "+1/+1", 1, you);
            }
        }
    }
    if has_power_at_least(game, 10) {
        gain_life(game, you, 10);
    }
    if has_power_at_least(game, 20) {
        win_game(game, you);
    }
    Some(())
}
