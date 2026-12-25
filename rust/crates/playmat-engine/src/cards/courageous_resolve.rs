//! Courageous Resolve: "Up to one target creature you control gains protection from each of your opponents until
//! end of turn. Draw a card. Fateful hour - If you have 5 or less life, you can't lose life this turn, you can't
//! lose the game this turn, and your opponents can't win the game this turn."

use super::*;
use crate::card::{Duration, Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CourageousResolve.CourageousResolveEffect", grant_protection),
    Handler::replacement(
        "CourageousResolve.CourageousResolveCantLoseLifeEffect",
        &[EventType::LoseLife],
        lose_life_applies,
        lose_life_replace,
    ),
    Handler::rule(
        "CourageousResolve.CourageousResolveWinLoseEffect",
        Rule::CantLoseOrWin(cant_lose_or_win),
    ),
];

fn grant_protection(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let filter = Filter(vec![Pred::Controller { who: "opponent".into() }]);
    let e = EffectDef::GainAbilityTargetEffect {
        ability: Box::new(AbilityDef::ProtectionAbility { filter, permanent_only: false }),
        duration: Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(target)]);
    Some(())
}

fn lose_life_applies(_: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::LoseLife && ev.player == cx.controller
}

fn lose_life_replace(_: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = 0;
    true
}

fn cant_lose_or_win(_: &Game, cx: &StaticCx, seat: Seat, wins: bool) -> bool {
    if wins {
        seat != cx.controller
    } else {
        seat == cx.controller
    }
}
