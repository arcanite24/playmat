//! Sakiko, Mother of Summer: "Whenever a creature you control deals combat damage to a player, add that much {G}.
//! Until end of turn, you don't lose this mana as steps and phases end."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "SakikoMotherOfSummer.SakikoMotherOfSummerTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new SakikoMotherOfSummerManaEffect(), StaticFilters.FILTER_CONTROLLED_CREATURE, false, SetTargetPointer.NONE, true)",
        any_batch,
    ),
    Handler::effect("SakikoMotherOfSummer.SakikoMotherOfSummerManaEffect", apply),
];

/// Adds `{G}` equal to the combat damage dealt (`item.x`), kept until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = cx.item.x.max(0) as u32;
    if n > 0 {
        let p = game.player_mut(cx.controller());
        p.mana_pool.colored[Color::G.index()] += n;
        p.eot_mana.colored[Color::G.index()] += n;
    }
    Some(())
}
