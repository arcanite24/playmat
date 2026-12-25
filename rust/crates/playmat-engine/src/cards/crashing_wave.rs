//! Crashing Wave: "Tap up to X target creatures, then distribute three stun counters among tapped creatures your
//! opponents control."

use super::*;
use crate::card::{Amount, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("CrashingWave.CrashingWaveEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = Filter(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Controller { who: "opponent".into() },
        Pred::Tapped { v: true },
    ]);
    let any = game.battlefield.iter().any(|&o| game.filter_matches(&filter, you, Some(cx.source_id()), o));
    if !any {
        return Some(());
    }
    let def = TargetDef::TargetPermanent {
        filter,
        min: 1,
        max: 3,
        distribute: Some(Amount::Fixed(3)),
        x_count: false,
        count: None,
    };
    let rule = item_rule(game, cx.item);
    let Some(chosen) = choose_target(game, d, you, &def, Some(cx.source_id()), &rule, false) else {
        return if d.stopped() { None } else { Some(()) };
    };
    let objs: Vec<ObjId> = chosen.iter().filter_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }).collect();
    let amounts = distribute(game, d, you, &Amount::Fixed(3), objs.len(), Some(cx.source_id()))?;
    for (o, n) in objs.into_iter().zip(amounts) {
        if game.obj(o).zone == Zone::Battlefield && n > 0 {
            add_counters_by(game, o, "stun", n, Some(you));
        }
    }
    Some(())
}
