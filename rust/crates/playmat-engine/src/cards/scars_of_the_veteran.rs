//! Scars of the Veteran: "Prevent the next 7 damage that would be dealt to any target this turn. If it's a creature,
//! put a +0/+1 counter on it for each 1 damage prevented this way at the beginning of the next end step."

use super::*;
use crate::card::CounterDef;
use crate::state::Delayed;
use std::sync::Arc;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ScarsOfTheVeteran.ScarsOfTheVeteranPreventDamageTargetEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["one_of:Duration.EndOfTurn"])];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || cx.left(game, 7) <= 0 {
        return false;
    }
    match (cx.targets.first(), ev.kind) {
        (Some((Target::Player(p), _)), EventType::DamagePlayer) => ev.player == *p,
        (Some((Target::Obj(o), zcc)), EventType::DamagePermanent) => {
            ev.target == Some(*o) && game.obj(*o).zcc == *zcc
        }
        _ => false,
    }
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 7);
    let prevented = cx.prevent(ev, left);
    if prevented <= 0 {
        return false;
    }
    cx.set_left(game, left - prevented);
    if let Some((Target::Obj(target), zcc)) = cx.targets.first().copied() {
        if game.obj(target).zone == Zone::Battlefield && game.obj(target).zcc == zcc {
            let effect = EffectDef::AddCountersTargetEffect {
                counter: CounterDef { name: "+0/+1".into(), amount: prevented },
                value: None,
                second: false,
            };
            let delayed = Delayed {
                rule: format!("At the beginning of the next end step, put {} +0/+1 counter(s) on it.", prevented),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![effect],
                source_zcc: game.obj(cx.source).zcc,
                fixed: vec![(target, zcc)],
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_end_step.push(StackItem {
                delayed: Some(Arc::new(delayed)),
                ..StackItem::spell(cx.source, cx.controller)
            });
        }
    }
    false
}
