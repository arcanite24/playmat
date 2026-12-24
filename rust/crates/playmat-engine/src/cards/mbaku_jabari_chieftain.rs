//! M'Baku, Jabari Chieftain: "At the beginning of your end step, if there is no monarch, target opponent becomes
//! the monarch. Whenever a creature attacks one of your opponents, if that player is the monarch, that creature
//! gets +1/+1 and gains trample until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MBakuJabariChieftain.MBakuJabariChieftainTriggeredAbility",
    "new AttacksAllTriggeredAbility(new BoostTargetEffect(1, 1, Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
    attacks_monarch_opponent,
)];

/// Triggers when a creature attacks an opponent who is the monarch, and rechecks that that player is still the
/// monarch on resolution.
fn attacks_monarch_opponent(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        if o.attacking_pw.is_none() {
            if let Some(p) = o.attacking {
                return p != item.controller && game.monarch == Some(p);
            }
        }
        return game.monarch == Some(game.opponent(item.controller));
    }
    o.attacking_pw.is_none() && o.attacking.is_some_and(|p| p != item.controller && game.monarch == Some(p))
}
