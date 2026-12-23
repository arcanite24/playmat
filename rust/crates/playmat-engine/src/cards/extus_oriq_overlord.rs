//! Extus, Oriq Overlord // Awaken the Blood Avatar: "As an additional cost to cast this spell, you may sacrifice any
//! number of creatures. This spell costs {2} less to cast for each creature sacrificed this way."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "ExtusOriqOverlord.AwakenTheBloodAvatarCostReductionEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.in_any_zone()];

fn applies(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.card == cx.source && of.face.name == "Awaken the Blood Avatar"
}

fn reduce(game: &Game, _cx: &StaticCx, of: &CostCx, cost: &mut ManaCost) {
    let n = if game.obj(of.card).zone == Zone::Stack {
        game.stack.iter().rev().find(|it| it.card == of.card).map_or(0, |it| it.x).max(0) as u32
    } else {
        game.battlefield
            .iter()
            .filter(|&&p| game.obj(p).controller == of.seat && game.has_type(p, CardType::Creature))
            .count() as u32
    };
    cost.generic = cost.generic.saturating_sub(n * 2);
}
