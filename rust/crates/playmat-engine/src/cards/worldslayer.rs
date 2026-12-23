//! Worldslayer: "Whenever equipped creature deals combat damage to a player, destroy all permanents other than
//! Worldslayer. Equip {5}"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Worldslayer.WorldslayerTriggeredAbility",
        r#"new DealsDamageToAPlayerAttachedTriggeredAbility(new WorldslayerEffect(), "equipped creature", false)"#,
        any_batch,
    ),
    Handler::effect("Worldslayer.WorldslayerEffect", destroy_others),
];

fn destroy_others(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let targets: Vec<ObjId> = game.battlefield.iter().copied().filter(|&id| id != src).collect();
    for id in targets {
        destroy(game, id);
    }
    Some(())
}
