//! Melira, the Living Cure: "If you would get one or more poison counters, instead you get one poison counter and
//! you can't get additional poison counters this turn."

use super::*;
use crate::state::ResolvedStatic;

const PREVENT: &str = "MeliraTheLivingCure.MeliraTheLivingCurePreventionEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "MeliraTheLivingCure.MeliraTheLivingCureReplacementEffect",
        &[EventType::AddCounters],
        applies_poison,
        replace_poison,
    ),
    Handler::replacement(
        "MeliraTheLivingCure.MeliraTheLivingCurePreventionEffect",
        &[EventType::AddCounters],
        applies_poison,
        prevent_poison,
    ),
];

fn applies_poison(_: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::AddCounters
        && ev.target.is_none()
        && ev.player == cx.controller
        && ev.counter.as_deref() == Some("poison")
        && ev.amount > 0
}

fn replace_poison(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = 1;
    let already_active = game.card_statics.iter().any(|r| {
        r.controller == cx.controller
            && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == PREVENT)
            && game
                .static_amounts
                .iter()
                .find(|(o, t, _)| *o == r.source && *t == r.timestamp)
                .map_or(0, |(_, _, n)| *n)
                == 0
    });
    if !already_active {
        if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(PREVENT)) {
            let timestamp = game.timestamp();
            let prevent_cx = StaticCx {
                source: cx.source,
                controller: cx.controller,
                timestamp,
                args: &[],
                effects: &[],
                filters: &[],
                abilities: &[],
                targets: &[],
            };
            // Skip the current add_poison event (already capped at 1) on the next loop pass, then prevent all others.
            prevent_cx.set_left(game, 1);
            game.card_statics.push(ResolvedStatic {
                effect: EffectDef::CardStatic {
                    handler,
                    args: Vec::new(),
                    effects: Vec::new(),
                    filters: Vec::new(),
                    abilities: Vec::new(),
                },
                source: cx.source,
                controller: cx.controller,
                timestamp,
                targets: Vec::new(),
                until_turn_of: None,
                lasting: false,
            });
        }
    }
    false
}

fn prevent_poison(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if cx.left(game, 0) > 0 {
        cx.set_left(game, 0);
        return false;
    }
    ev.amount = 0;
    true
}
