//! Medomai's Prophecy:
//! III: "When you cast a spell with the chosen name for the first time this turn, draw two cards."
//! IV: "Look at the top card of each player's library."

use super::*;

const MATCHES_NAME: &str = "MedomaisProphecy.MedomaisProphecyMatchesName";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MedomaisProphecy.MedomaisProphecyTriggerEffect", trigger_effect),
    Handler::predicate("MedomaisProphecy.MedomaisProphecyMatchesName", matches_name),
    Handler::effect("MedomaisProphecy.MedomaisProphecyLookEffect", look_effect),
];

/// Chapter III: if a card name was chosen for this Saga, adds a one-shot end-of-turn delayed trigger that draws two
/// cards when its controller casts a spell with that name.
fn trigger_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((_, name)) = game.names_chosen.iter().rev().find(|(o, _)| *o == cx.source_id()) else {
        return Some(());
    };
    if name.is_empty() {
        return Some(());
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CreateDelayedTriggerEffect",
        "end_of_turn": true,
        "once": true,
        "no_copy_targets": true,
        "ability": {
            "class": "TriggeredAbility",
            "on": {
                "e": "spell_cast",
                "filter": [{"p": "card", "handler": MATCHES_NAME}],
                "who": "you"
            },
            "effects": [{"class": "DrawCardSourceControllerEffect", "amount": 2}],
            "optional": false,
            "rule": "When you cast a spell with the chosen name for the first time this turn, draw two cards."
        }
    }))
    .ok()?;
    cx.run(game, d, &[effect]);
    Some(())
}

/// Checks whether the cast spell matches the name chosen for the delayed trigger's source Saga.
fn matches_name(game: &Game, _you: Seat, src: Option<ObjId>, id: ObjId) -> bool {
    let Some(holder) = src else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some((_, name)) = game.names_chosen.iter().rev().find(|(o, _)| *o == dt.source.0) else {
        return false;
    };
    !name.is_empty() && game.obj(id).name() == name
}

/// Chapter IV: looks at the top card of each player's library in range order starting with the controller.
fn look_effect(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    for offset in 0..game.seats() {
        let p = (you + offset) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(&top) = game.player(p).library.first() {
            game.looked_at.push(crate::state::LookedAt {
                viewer: you,
                source: src,
                zcc,
                bare: false,
                cards: vec![top],
            });
        }
    }
    Some(())
}
