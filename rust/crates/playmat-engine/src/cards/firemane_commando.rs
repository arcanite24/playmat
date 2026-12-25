//! Firemane Commando: "Flying. Whenever you attack with two or more creatures, draw a card. Whenever another player
//! attacks with two or more creatures, they draw a card if none of those creatures attacked you."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FiremaneCommando.FiremaneCommandoTriggeredAbility",
        "new AureliaTheLawAboveTriggeredAbility(new FiremaneCommandoDrawEffect(), 2)",
        another_player_attacks_not_you,
    ),
    Handler::effect("FiremaneCommando.FiremaneCommandoDrawEffect", draw_for_attacker),
];

fn another_player_attacks_not_you(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let you = t.controller;
    // Matches `FiremaneCommandoTriggeredAbility.checkTrigger`: always triggers when another player attacks with 2+
    // creatures, and only draws if none of those creatures attacked `you`.
    game.active.is_some_and(|a| a != you) && attackers(game).len() >= 2
}

fn draw_for_attacker(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let you_attacked = attackers(game).iter().any(|&a| {
        let o = game.obj(a);
        o.attacking == Some(you) && o.attacking_pw.is_none()
    });
    if !you_attacked {
        if let Some(attacker) = game.active.filter(|a| *a != you) {
            draw_one(game, attacker, &[]);
        }
    }
    Some(())
}
