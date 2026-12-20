//! Tenuous Truce: "Enchant opponent. At the beginning of enchanted opponent's end step, you and that player each draw
//! a card. When you attack enchanted opponent or a planeswalker they control or when they attack you or a planeswalker
//! you control, sacrifice Tenuous Truce."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TenuousTruce.TenuousTruceAttackTriggeredAbility",
    "new AureliaTheLawAboveTriggeredAbility(new SacrificeSourceEffect(), 1)",
    truce_broken,
)];

/// `DECLARED_ATTACKERS`: you attack enchanted opponent (or a planeswalker they control), or they attack you (or a
/// planeswalker you control). Returns true on resolution because there is no intervening "if" clause.
fn truce_broken(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let s = game.obj(t.card);
    if s.zone != Zone::Battlefield || t.ability.is_some_and(|(_, z)| s.zcc != z) {
        return false;
    }
    let Some(enchanted) = s.attached_to_player else { return false };
    let you = t.controller;
    let target = match game.active {
        Some(a) if a == you => enchanted,
        Some(a) if a == enchanted => you,
        _ => return false,
    };
    attackers(game).iter().any(|&id| {
        let o = game.obj(id);
        o.attacking == Some(target) || o.attacking_pw.is_some_and(|(pw, _)| game.obj(pw).controller == target)
    })
}
