//! Heroism: "Sacrifice a white creature: For each attacking red creature, prevent all combat damage that would be
//! dealt by that creature this turn unless its controller pays {2}{R}."

use super::*;
use crate::card::{Color, ManaCost};
use crate::state::ResolvedStatic;

const PREVENT_HANDLER: &str = "Heroism.PreventCombatDamageByTarget";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Heroism.HeroismEffect", apply),
    Handler::replacement(
        PREVENT_HANDLER,
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        replace,
    ),
];

/// Asks the active player to pay {2}{R} for each attacking red creature they control; for each one not paid,
/// prevents all combat damage it would deal this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == active
                && !o.phased_out
                && game.has_type(p, CardType::Creature)
                && o.attacking.is_some()
                && game.colors(p).contains(&Color::R)
        })
        .collect();
    let cost = ManaCost::parse("{2}{R}").ok()?;
    let mut to_prevent = Vec::new();
    for creature in attackers {
        let msg = format!(
            "Pay {{2}}{{R}}? If you don't, {}'s combat damage will be prevented this turn.",
            log::object(game, creature)
        );
        let paid = if choose_use(game, d, active, &msg)? {
            let ok = pay_mana(game, d, active, &cost);
            if d.stopped() {
                return None;
            }
            ok
        } else {
            false
        };
        if !paid {
            to_prevent.push(creature);
        }
    }
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PREVENT_HANDLER})).ok()?;
    for creature in to_prevent {
        if game.obj(creature).zone != Zone::Battlefield {
            continue;
        }
        let zcc = game.obj(creature).zcc;
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: effect.clone(),
            source: cx.source_id(),
            controller: cx.controller(),
            timestamp,
            targets: vec![(Target::Obj(creature), zcc)],
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}

/// Matches any preventable combat damage event dealt by the tracked creature.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, true) && ev.source.is_some() && cx.target_obj(game, 0) == ev.source
}

/// Prevents all combat damage from the event.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
