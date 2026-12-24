//! Mark of Sakiko: "Enchant creature. Enchanted creature has 'Whenever this creature deals combat damage to a player,
//! add that much {G}. Until end of turn, you don't lose this mana as steps and phases end.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MarkOfSakiko.MarkOfSakikoTriggeredAbility",
        "new DealsCombatDamageToAPlayerTriggeredAbility(new MarkOfSakikoManaEffect(), false)",
        always,
    ),
    Handler::effect("MarkOfSakiko.MarkOfSakikoManaEffect", add_green_mana),
];

fn always(_game: &Game, _item: &StackItem) -> bool {
    true
}

/// Adds `{G}` equal to the combat damage dealt (`cx.item.x`), kept until end of turn.
fn add_green_mana(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = cx.item.x.max(0) as u32;
    if n > 0 {
        let p = game.player_mut(cx.controller());
        p.mana_pool.colored[Color::G.index()] += n;
        p.eot_mana.colored[Color::G.index()] += n;
    }
    Some(())
}
