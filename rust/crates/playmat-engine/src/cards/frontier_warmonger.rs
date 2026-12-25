//! Frontier Warmonger: "Whenever one or more creatures attack one of your opponents or a planeswalker they
//! control, those creatures gain menace until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FrontierWarmonger.FrontierWarmongerTriggeredAbility",
    "new AttacksAllTriggeredAbility(new GainAbilityTargetEffect(new MenaceAbility(), Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false, false)",
    attacks_opponent_or_pw,
)];

fn attacks_opponent_or_pw(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let o = game.obj(attacker);
    if o.zone != Zone::Battlefield {
        return false;
    }
    if let Some(defender) = o.attacking {
        return defender != item.controller;
    }
    if let Some((pw, zcc)) = o.attacking_pw {
        let p = game.obj(pw);
        return p.zone == Zone::Battlefield && p.zcc == zcc && p.controller != item.controller;
    }
    false
}
