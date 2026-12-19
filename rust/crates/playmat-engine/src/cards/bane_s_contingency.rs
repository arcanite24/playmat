//! Bane's Contingency: "Counter target spell. If that spell targets a commander you control, instead counter that
//! spell, scry 2, then draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BanesContingency.BanesContingencyEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let you = cx.controller();
    let targets_your_commander = game
        .stack
        .iter()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .is_some_and(|i| {
            i.targets.iter().flat_map(|g| g.iter()).any(|t| {
                if let Target::Obj(o) = t {
                    let obj = game.obj(*o);
                    obj.zone == Zone::Battlefield && obj.controller == you && obj.is_commander
                } else {
                    false
                }
            })
        });
    cx.run_on(game, d, &[EffectDef::CounterTargetEffect], vec![Target::Obj(spell)]);
    if targets_your_commander {
        if !scry(game, d, you, 2, "scry 2") {
            return None;
        }
        draw(game, you, 1);
    }
    Some(())
}
