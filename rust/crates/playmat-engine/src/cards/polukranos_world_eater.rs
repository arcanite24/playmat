//! Polukranos, World Eater: "{X}{X}{G}: Monstrosity X. When Polukranos, World Eater becomes monstrous, it deals X
//! damage divided as you choose among any number of target creatures your opponents control. Each of those creatures
//! deals damage equal to its power to Polukranos."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::target(
        "PolukranosWorldEater.PolukranosWorldEaterAdjuster",
        "new TargetCreaturePermanentAmount(GetXValue.instance, StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE)",
        always_true,
    ),
    Handler::effect("PolukranosWorldEater.PolukranosWorldEaterEffect", apply),
];

/// `PolukranosWorldEaterAdjuster` uses `StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE` with no extra predicate.
fn always_true(_game: &Game, _you: Seat, _source: Option<ObjId>, _id: ObjId) -> bool {
    true
}

/// Deals the divided X damage from Polukranos to each still-legal targeted creature, then each of those creatures
/// deals damage equal to its power to Polukranos if Polukranos is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let chosen = cx.item.targets.first().cloned().unwrap_or_default();
    let ok = cx.legal.first().cloned().unwrap_or_default();
    let src = cx.source_id();
    let mut dealt: Vec<ObjId> = Vec::new();
    for (t, amount) in chosen.iter().zip(cx.item.target_amounts.iter()) {
        if let Target::Obj(o) = *t {
            if ok.contains(t) && game.obj(o).zone == Zone::Battlefield {
                dealt.push(o);
                deal_damage(game, src, Target::Obj(o), *amount, false);
            }
        }
    }
    if cx.source_on_battlefield(game) {
        for o in dealt {
            let power = game.power_toughness(o).0;
            if power > 0 {
                deal_damage(game, o, Target::Obj(src), power, false);
            }
        }
    }
    Some(())
}
