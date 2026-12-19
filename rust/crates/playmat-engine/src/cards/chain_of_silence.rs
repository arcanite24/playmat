//! Chain of Silence: "Prevent all damage target creature would deal this turn. That creature's controller may
//! sacrifice a land. If the player does, they may copy this spell and may choose a new target for that copy."

use super::*;
use crate::state::ResolvedStatic;

const PREVENT_HANDLER: &str = "ChainOfSilence.PreventDamageByTarget";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChainOfSilence.ChainOfSilenceEffect", apply),
    Handler::replacement(
        PREVENT_HANDLER,
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        replace,
    ),
];

/// Registers a this-turn damage-prevention replacement effect on the targeted creature, then lets its controller
/// sacrifice a land to optionally copy this spell.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PREVENT_HANDLER})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp,
        targets: vec![(Target::Obj(target), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    let ctrl = game.obj(target).controller;
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == ctrl && game.has_type(o, CardType::Land))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, ctrl, &lands, &lands, 0, 1, &rule)?;
    if let Some(&land) = chosen.first() {
        if game.obj(land).zone == Zone::Battlefield {
            sacrifice(game, land);
            if game.obj(land).zone != Zone::Battlefield && choose_use(game, d, ctrl, "Copy the spell?")? {
                copy_spell_with(game, d, cx.item, ctrl, true, false)?;
            }
        }
    }
    Some(())
}

/// Matches any preventable damage event dealt by the targeted permanent.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.source.is_some() && cx.target_obj(game, 0) == ev.source
}

/// Prevents all damage from the event.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
