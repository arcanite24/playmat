//! Torgaar, Famine Incarnate: "As an additional cost to cast this spell, you may sacrifice any number of creatures.
//! This spell costs {2} less to cast for each creature sacrificed this way. When Torgaar, Famine Incarnate enters,
//! up to one target player's life total becomes half their starting life total, rounded down."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TorgaarFamineIncarnate.TorgaarFamineIncarnateEffect", set_half_starting_life),
    Handler::cost(
        "TorgaarFamineIncarnate.TorgaarFamineIncarnateEffectCostReductionEffect",
        CostKind::Reduce,
        applies,
        reduce,
    )
    .in_any_zone(),
];

fn set_half_starting_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    let to = game.starting_life / 2;
    let life = game.player(p).life;
    if to > life {
        gain_life(game, p, to - life);
    } else if to < life {
        lose_life(game, p, life - to);
    }
    Some(())
}

fn applies(_game: &Game, cx: &StaticCx, cost_cx: &CostCx) -> bool {
    cost_cx.ability.is_none() && cost_cx.card == cx.source
}

fn reduce(game: &Game, cx: &StaticCx, cost_cx: &CostCx, cost: &mut ManaCost) {
    let n = if let Some(item) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == cost_cx.card && i.ability.is_none())
    {
        item.x.max(0) as u32
    } else {
        game.battlefield
            .iter()
            .filter(|&&p| game.obj(p).controller == cx.controller && game.has_type(p, CardType::Creature))
            .count() as u32
    };
    cost.generic = cost.generic.saturating_sub(2 * n);
}
