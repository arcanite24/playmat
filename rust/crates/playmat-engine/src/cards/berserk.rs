//! Berserk: "Cast Berserk only before the combat damage step. Target creature gains trample and gets +X/+0 until end
//! of turn, where X is its power. At the beginning of the next end step, destroy that creature if it attacked this
//! turn."

use super::*;
use crate::state::{Delayed, Step};

const DELAYED_DESTROY: &str = "Berserk.BerserkDelayedDestroyEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::rule("Berserk.BerserkReplacementEffect", Rule::CantCast(cant_cast)).in_any_zone(),
    Handler::effect("Berserk.BerserkDestroyEffect", schedule_destroy),
    Handler::effect(DELAYED_DESTROY, delayed_destroy),
];

fn cant_cast(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _face: &CardDef) -> bool {
    id == cx.source
        && matches!(
            game.step,
            Some(
                Step::FirstCombatDamage
                    | Step::CombatDamage
                    | Step::EndCombat
                    | Step::PostcombatMain
                    | Step::EndTurn
                    | Step::Cleanup
            )
        )
}

fn schedule_destroy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let zcc = game.obj(target).zcc;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DELAYED_DESTROY})).ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, destroy that creature if it attacked this turn.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: vec![(target, zcc)],
        return_tapped: Vec::new(),
        targets: vec![Target::Obj(target)],
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

fn delayed_destroy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let zcc = game.obj(target).zcc;
    if game.obj(target).zone == Zone::Battlefield && game.attacked_this_turn.contains(&(target, zcc)) {
        destroy(game, target);
    }
    Some(())
}
