//! Sith Eternal Lightning: "This spell can't be countered. Tap all creatures your opponents control. Those creatures
//! don't untap during their controller's next untap step. Scry 4."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SithEternalLightning.SithEternalLightningEffect", apply)
    .effects(&["new DontUntapInControllersNextUntapStepTargetEffect()"])];

/// Taps every creature controlled by an opponent and prevents each of them from untapping during its controller's next
/// untap step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for k in 1..seats {
        let opp = (you + k) % seats;
        if game.player(opp).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                !o.phased_out && o.controller == opp && game.has_type(id, CardType::Creature)
            })
            .collect();
        for c in creatures {
            if game.obj(c).zone == Zone::Battlefield {
                tap(game, c);
                cx.run_on(game, d, cx.effects, vec![Target::Obj(c)]);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
