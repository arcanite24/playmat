//! Gideon, Champion of Justice: "-15: Exile all other permanents." (`GideonExileAllOtherPermanentsEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "GideonChampionOfJustice.GideonExileAllOtherPermanentsEffect",
    apply,
)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let to_exile: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !(id == src && game.obj(id).zcc == zcc))
        .collect();
    for id in to_exile {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Exile);
        }
    }
    Some(())
}
