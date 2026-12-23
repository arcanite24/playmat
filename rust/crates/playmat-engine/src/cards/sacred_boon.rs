//! Sacred Boon: "Prevent the next 3 damage that would be dealt to target creature this turn. At the beginning of the
//! next end step, put a +0/+1 counter on that creature for each 1 damage prevented this way."

use super::*;
use crate::card::CounterDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SacredBoon.SacredBoonPreventDamageTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["one_of:Duration.EndOfTurn"])];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && cx.left(game, 3) > 0
        && cx.target_obj(game, 0).is_some_and(|o| game.obj(o).zone == Zone::Battlefield && ev.target == Some(o))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 3);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    if prevented > 0 {
        if let Some(target) = cx.target_obj(game, 0).filter(|o| game.obj(*o).zone == Zone::Battlefield) {
            let target_zcc = game.obj(target).zcc;
            let src_zcc = game.obj(cx.source).zcc;
            let rule = format!(
                "At the beginning of the next end step, put {} +0/+1 counter{} on that creature.",
                prevented,
                if prevented == 1 { "" } else { "s" }
            );
            let delayed = Delayed {
                rule,
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::AddCountersTargetEffect {
                    counter: CounterDef { name: "+0/+1".into(), amount: prevented },
                    value: None,
                    second: false,
                }],
                source_zcc: src_zcc,
                fixed: vec![(target, target_zcc)],
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_end_step
                .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source, cx.controller) });
        }
    }
    false
}
