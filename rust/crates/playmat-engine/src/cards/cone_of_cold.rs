//! Cone of Cold: "10-19 | Tap all creatures your opponents control. Those creatures don't untap during their
//! controllers' next untap steps."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConeOfCold.ConeOfColdEffect", apply)];

/// Marks every creature your opponents currently control to skip its controller's next untap step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let all: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller != you && game.has_type(o, CardType::Creature))
        .collect();
    for o in all {
        let zcc = game.obj(o).zcc;
        if !game.skip_next_untap.contains(&(o, zcc)) {
            game.skip_next_untap.push((o, zcc));
        }
    }
    Some(())
}
