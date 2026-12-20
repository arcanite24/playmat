//! Hum of the Radix: "Each artifact spell costs {1} more to cast for each artifact its controller controls."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "HumOfTheRadix.HumOfTheRadixCostIncreaseEffect",
    CostKind::Increase,
    is_artifact_spell,
    increase_by_artifacts,
)];

fn is_artifact_spell(_: &Game, _: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.face.types.contains(&CardType::Artifact)
}

fn increase_by_artifacts(game: &Game, _: &StaticCx, of: &CostCx, cost: &mut ManaCost) {
    let n = game
        .battlefield
        .iter()
        .filter(|&&id| {
            !game.obj(id).phased_out && game.obj(id).controller == of.seat && game.has_type(id, CardType::Artifact)
        })
        .count() as u32;
    cost.generic += n;
}
