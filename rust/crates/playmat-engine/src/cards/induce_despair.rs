//! Induce Despair: "As an additional cost to cast this spell, reveal a creature card from your hand. Target creature
//! gets -X/-X until end of turn, where X is the revealed card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InduceDespair.InduceDespairEffect", apply)];

/// Gives target creature -X/-X until end of turn, where X is the mana value of the card revealed as an additional cost.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let mv: i32 = cx.item.cost_revealed.iter().map(|&c| game.obj(c).def.mana_value() as i32).sum();
    boost(game, creature, -mv, -mv, Duration::EndOfTurn);
    Some(())
}
