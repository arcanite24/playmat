//! Mystic Reflection: "Choose target nonlegendary creature. The next time one or more creatures or planeswalkers
//! enter the battlefield this turn, they enter as copies of the chosen creature instead. Foretell {U}"

use super::*;
use crate::state::ResolvedStatic;

const REP_HANDLER: &str = "MysticReflection.MysticReflectionReplacementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MysticReflection.MysticReflectionEffect", apply),
    Handler::replacement(REP_HANDLER, &[EventType::EntersBattlefield], applies, replace),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardStatic",
        "handler": REP_HANDLER,
    })) else {
        return Some(());
    };
    let zcc = game.obj(target).zcc;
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
    Some(())
}

fn current_batch_tag(game: &Game, entering: ObjId) -> i32 {
    if !game.entering_together.is_empty() && game.entering_together.contains(&entering) {
        game.entering_together[0].0 as i32 + 1
    } else {
        -1
    }
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(entering) = ev.target else {
        return false;
    };
    if !game.has_type(entering, CardType::Creature) && !game.has_type(entering, CardType::Planeswalker) {
        return false;
    }
    let state = cx.left(game, 0);
    if state != 0 {
        let tag = current_batch_tag(game, entering);
        if tag < 0 || state != tag {
            return false;
        }
    }
    cx.targets.first().is_some_and(|(t, _)| matches!(t, Target::Obj(_)))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(entering) = ev.target else {
        return false;
    };
    let Some(&(Target::Obj(copied_id), copied_zcc)) = cx.targets.first() else {
        return false;
    };
    let copied_obj = game.obj(copied_id);
    let copied_def = if copied_obj.zone == Zone::Battlefield && copied_obj.zcc == copied_zcc {
        copied_obj.def.clone()
    } else if let Some(lki) = &copied_obj.lki_def {
        lki.clone()
    } else {
        copied_obj.def.clone()
    };
    let state = cx.left(game, 0);
    if state == 0 {
        let tag = current_batch_tag(game, entering);
        cx.set_left(game, tag);
    }
    let o = game.obj_mut(entering);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.def = copied_def;
    false
}
