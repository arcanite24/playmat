//! Dread Wight: "At end of combat, put a paralyzation counter on each creature blocking or blocked by Dread Wight
//! and tap those creatures. Each of those creatures doesn't untap during its controller's untap step for as long as it
//! has a paralyzation counter on it. Each of those creatures gains '{4}: Remove a paralyzation counter from this
//! creature.'"

use super::*;
use crate::state::{Grant, ResolvedStatic};

const DONT_UNTAP: &str = "DreadWight.DreadWightDoNotUntapEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "DreadWight.DreadWightTriggeredAbility",
        "new BlocksOrBlockedSourceTriggeredAbility($0, false)",
        any_batch,
    ),
    Handler::effect("DreadWight.DreadWightEffect", apply),
    Handler::rule(DONT_UNTAP, Rule::CantUntap(cant_untap)),
    Handler::condition("DreadWight.DreadWightCounterCondition", has_paralyzation_counter),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    add_counters_by(game, perm, "paralyzation", 1, Some(cx.controller()));
    game.obj_mut(perm).tapped = true;

    let perm_zcc = game.obj(perm).zcc;
    if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(DONT_UNTAP)) {
        let effect = EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        };
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: cx.source_id(),
            controller: cx.controller(),
            timestamp,
            targets: vec![(Target::Obj(perm), perm_zcc)],
            until_turn_of: None,
            lasting: true,
        });
    }

    let Ok(remove_ab) = serde_json::from_value::<AbilityDef>(serde_json::json!({
        "class": "SimpleActivatedAbility",
        "cost": [{"class": "ManaCost", "cost": "{4}"}],
        "effects": [{"class": "RemoveCounterSourceEffect", "counter": {"name": "paralyzation", "amount": 1}}],
        "rule": "{4}: Remove a paralyzation counter from this creature."
    })) else {
        return Some(());
    };
    Arc::make_mut(&mut game.grants).push(Grant {
        target: perm,
        zcc: perm_zcc,
        ability: remove_ab,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    Some(())
}

fn cant_untap(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(target) = cx.target_obj(game, 0) else {
        return false;
    };
    if id != target {
        return false;
    }
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.counter("paralyzation") > 0
        && game.active == Some(o.controller)
}

fn has_paralyzation_counter(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    o.zone == Zone::Battlefield && o.counter("paralyzation") > 0
}
