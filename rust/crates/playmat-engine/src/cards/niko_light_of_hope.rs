//! Niko, Light of Hope: "When Niko, Light of Hope enters, create two Shard tokens. {2}, {T}: Exile target
//! nonlegendary creature you control. Shards you control become copies of it until the beginning of the next end step.
//! Return it to the battlefield under its owner's control at the beginning of the next end step."

use super::*;
use crate::state::Delayed;

const END_STEP_HANDLER: &str = "NikoLightOfHope.NikoLightOfHopeReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NikoLightOfHope.NikoLightOfHopeEffect", apply),
    Handler::effect(END_STEP_HANDLER, at_next_end_step),
];

/// Exiles the targeted nonlegendary creature you control, makes Shards you control copies of it until the next end
/// step, and schedules reverting those Shards and returning the exiled card at the beginning of the next end step.
/// (Caveat: if activated during an end step itself, `eot_copy` also clears at cleanup before the next turn's end step.)
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let copy_def = game.obj(target).copiable();
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone != Zone::Exile {
        return Some(());
    }
    let exiled_zcc = game.obj(target).zcc;
    game.exiled_for_source.push((src, cx.source.1, target));

    let shards: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && !game.obj(o).phased_out && game.has_subtype(o, "Shard"))
        .collect();
    let mut args = vec![target.0.to_string(), exiled_zcc.to_string()];
    for shard in shards {
        let zcc = game.obj(shard).zcc;
        become_copy_until_end_of_turn(game, shard, copy_def.clone());
        args.push(shard.0.to_string());
        args.push(zcc.to_string());
    }
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": END_STEP_HANDLER,
        "args": args,
    })) else {
        return Some(());
    };
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return that card to the battlefield under its owner's control."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

/// Reverts the Shards that copied the exiled creature and returns the exiled card (if not a token) to the battlefield
/// under its owner's control.
fn at_next_end_step(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut iter = cx.args.iter();
    let Some(exiled_id) = iter.next().and_then(|s| s.parse().ok()).map(ObjId) else {
        return Some(());
    };
    let Some(exiled_zcc) = iter.next().and_then(|s| s.parse::<u32>().ok()) else {
        return Some(());
    };
    while let (Some(shard_s), Some(zcc_s)) = (iter.next(), iter.next()) {
        let (Ok(shard_raw), Ok(shard_zcc)) = (shard_s.parse(), zcc_s.parse::<u32>()) else {
            continue;
        };
        let shard = ObjId(shard_raw);
        let ob = game.obj_mut(shard);
        if ob.zone == Zone::Battlefield && ob.zcc == shard_zcc && ob.eot_copy.is_some() {
            if let Some(orig) = ob.until_end_of_turn_def.take() {
                ob.def = orig;
            }
            ob.eot_copy = None;
        }
    }
    let ex = game.obj(exiled_id);
    if !ex.token && ex.zone == Zone::Exile && ex.zcc == exiled_zcc {
        let owner = ex.owner;
        put_onto_battlefield(game, d, exiled_id, owner);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
