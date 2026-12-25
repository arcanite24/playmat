//! Phelia, Exuberant Shepherd: "Whenever Phelia, Exuberant Shepherd attacks, exile up to one other target nonland
//! permanent. At the beginning of the next end step, return that card to the battlefield under its owner's control.
//! If it entered under your control, put a +1/+1 counter on Phelia."

use super::*;

const RETURN_EFFECT: &str = "PheliaExuberantShepherd.PheliaExuberantShepherdEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PheliaExuberantShepherd.PheliaExuberantShepherdExileEffect", exile_and_schedule),
    Handler::effect(RETURN_EFFECT, return_and_counter),
];

fn exile_and_schedule(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut fixed = Vec::new();
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            let is_token = game.obj(target).token;
            game.move_to(target, Zone::Exile);
            if !is_token && game.obj(target).zone == Zone::Exile {
                let zcc = game.obj(target).zcc;
                game.obj_mut(target).exiled_with = Some(cx.source);
                fixed.push((target, zcc));
            }
        }
    }
    let ret_eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_EFFECT})).ok()?;
    // Match PheliaExuberantShepherd.java: the delayed trigger is created even if exiling failed or had no target.
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, return that card to the battlefield under its owner's control. If it entered under your control, put a +1/+1 counter on {this}.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![ret_eff],
        source_zcc: cx.source.1,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

fn return_and_counter(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Exile || game.obj(card).token {
        return Some(());
    }
    let owner = game.obj(card).owner;
    put_onto_battlefield(game, d, card, owner);
    if d.stopped() {
        return None;
    }
    let entered_yours = game.obj(card).zone == Zone::Battlefield && game.obj(card).controller == you;
    if entered_yours && cx.source_on_battlefield(game) {
        let src = cx.source_id();
        let n = counters_to_add(game, src, "+1/+1", 1, Some(you), false);
        if n > 0 {
            game.obj_mut(src).add_counters("+1/+1", n);
            note(game, EventKind::Counters, Some(you), None, Some(Target::Obj(src)), n);
            counters_put_triggers(game, src, "+1/+1", n, Some(you));
        }
    }
    Some(())
}
