//! Huntmaster of the Fells (Ravager of the Fells): "Whenever this creature transforms into Ravager of the Fells, it
//! deals 2 damage to target opponent or planeswalker and 2 damage to up to one target creature that player or that
//! planeswalker's controller controls."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HuntmasterOfTheFells.RavagerOfTheFellsEffect", apply),
    Handler::target(
        "HuntmasterOfTheFells.RavagerOfTheFellsTarget",
        "new TargetPermanent(0, 1, StaticFilters.FILTER_PERMANENT_CREATURE)",
        valid_second_target,
    ),
];

/// Deals 2 damage to each legal target across all target groups.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let targets: Vec<Target> = cx.legal.iter().flatten().copied().collect();
    for t in targets {
        deal_damage(game, src, t, 2, false);
    }
    Some(())
}

/// Ensures the second target creature is controlled by the first target player or planeswalker's controller.
fn valid_second_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(first) = game.chosen_before.first().copied() else {
        return true;
    };
    let need = match first {
        Target::Player(p) => p,
        Target::Obj(o) => {
            if o == id {
                return false;
            }
            game.obj(o).controller
        }
    };
    game.obj(id).controller == need
}
