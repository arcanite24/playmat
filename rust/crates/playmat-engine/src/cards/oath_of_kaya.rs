//! Oath of Kaya: "When Oath of Kaya enters, it deals 3 damage to any target and you gain 3 life. Whenever an opponent
//! attacks a planeswalker you control with one or more creatures, Oath of Kaya deals 2 damage to that player and you
//! gain 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "OathOfKaya.OathOfKayaTriggeredAbility",
        "new AureliaTheLawAboveTriggeredAbility(new OathOfKayaEffect(), 1)",
        attacks_your_planeswalker,
    ),
    Handler::effect("OathOfKaya.OathOfKayaEffect", apply),
];

/// Matches Java's `OathOfKayaTriggeredAbility.checkTrigger` (no intervening-if recheck on resolution).
/// True when the active opponent is attacking a planeswalker you control with at least one creature.
fn attacks_your_planeswalker(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let you = item.controller;
    let Some(active) = game.active else { return false };
    if active == you {
        return false;
    }
    game.battlefield.iter().copied().any(|id| {
        let o = game.obj(id);
        o.controller == active
            && game.has_type(id, CardType::Creature)
            && o.attacking_pw.is_some_and(|(pw, _)| {
                let target = game.obj(pw);
                target.zone == Zone::Battlefield
                    && !target.phased_out
                    && target.controller == you
                    && game.has_type(pw, CardType::Planeswalker)
            })
    })
}

/// Deals 2 noncombat damage to the attacking opponent and gains you 2 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = game.active.filter(|&s| s != you) else { return Some(()) };
    deal_damage(game, cx.source_id(), Target::Player(opp), 2, false);
    gain_life(game, you, 2);
    Some(())
}
