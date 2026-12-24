//! Lightmine Field: "Whenever one or more creatures attack, Lightmine Field deals damage to each of those creatures
//! equal to the number of attacking creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "LightmineField.LightmineFieldTriggeredAbility",
        "new AureliaTheLawAboveTriggeredAbility(new LightmineFieldEffect(), 1)",
        any_batch,
    ),
    Handler::effect("LightmineField.LightmineFieldEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).attacking.is_some())
        .collect();
    let damage = attackers.len() as i32;
    if damage <= 0 {
        return Some(());
    }
    let src = cx.source_id();
    for attacker in attackers {
        deal_damage(game, src, Target::Obj(attacker), damage, false);
    }
    Some(())
}
