//! Flickerform: "Enchant creature. {2}{W}{W}: Exile enchanted creature and all Auras attached to it. At the beginning
//! of the next end step, return that card to the battlefield under its owner's control. If you do, return the other
//! cards exiled this way to the battlefield under their owners' control attached to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Flickerform.FlickerformEffect", apply),
    Handler::effect("Flickerform.FlickerformReturnEffect", return_apply),
];

/// Exiles the enchanted creature and all Auras attached to it into Flickerform's exile zone, and sets up a delayed
/// trigger to return them at the beginning of the next end step if the creature is not a token.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let src_obj = game.obj(src);
    let attached = if src_obj.zone == Zone::Battlefield && src_obj.zcc == cx.source.1 {
        src_obj.attached_to
    } else {
        src_obj.lki_attached_to
    };
    let Some((enchanted, enc_zcc)) = attached else {
        return Some(());
    };
    if game.obj(enchanted).zone != Zone::Battlefield || game.obj(enchanted).zcc != enc_zcc {
        return Some(());
    }
    let mut to_exile = vec![enchanted];
    for a in game.attachments(enchanted).collect::<Vec<_>>() {
        if game.has_subtype(a, "Aura") {
            to_exile.push(a);
        }
    }
    for id in to_exile {
        game.move_to(id, Zone::Exile);
        if game.obj(id).zone == Zone::Exile {
            game.obj_mut(id).exiled_with = Some(cx.source);
        }
    }
    if game.obj(enchanted).zone == Zone::Exile {
        let enc_exile_zcc = game.obj(enchanted).zcc;
        let ret_effect: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "CardEffect",
            "handler": "Flickerform.FlickerformReturnEffect",
        }))
        .ok()?;
        let delayed = Delayed {
            rule: "At the beginning of the next end step, return that card to the battlefield under its owner's control. If you do, return the other cards exiled this way to the battlefield under their owners' control attached to that creature.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![ret_effect],
            source_zcc: cx.source.1,
            fixed: vec![(enchanted, enc_exile_zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    }
    Some(())
}

/// Returns the exiled creature card under its owner's control, then returns any other cards exiled by Flickerform
/// (attaching Auras that can legally enchant the returned creature).
fn return_apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(enchanted) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(enchanted).zone != Zone::Exile || game.obj(enchanted).token {
        return Some(());
    }
    let owner = game.obj(enchanted).owner;
    enter_battlefield(game, d, enchanted, owner, false);
    if d.stopped() {
        return None;
    }
    if game.obj(enchanted).zone != Zone::Battlefield {
        return Some(());
    }
    let new_zcc = game.obj(enchanted).zcc;
    let others: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| c != enchanted && game.obj(c).exiled_with == Some(cx.source))
        .collect();
    let mut to_return = Vec::new();
    for card in others {
        let is_aura =
            game.obj(card).def.is(CardType::Enchantment) && game.obj(card).def.subtypes.iter().any(|s| s == "Aura");
        if is_aura {
            let aura_owner = game.obj(card).owner;
            let targets = game.obj(card).def.spell.targets.clone();
            let can_attach = targets.iter().any(|t| match t {
                TargetDef::TargetPermanent { filter, .. } => {
                    game.filter_matches(filter, aura_owner, Some(card), enchanted)
                }
                _ => false,
            });
            if !can_attach {
                continue;
            }
        }
        to_return.push((card, is_aura));
    }
    for (card, is_aura) in to_return {
        let card_owner = game.obj(card).owner;
        if is_aura {
            game.attach_entering = Some((card, enchanted, new_zcc));
        }
        enter_battlefield(game, d, card, card_owner, false);
        if is_aura && game.attach_entering.is_some_and(|(a, _, _)| a == card) {
            game.attach_entering = None;
        }
        if d.stopped() {
            return None;
        }
        if is_aura && game.obj(card).zone == Zone::Battlefield && game.obj(enchanted).zone == Zone::Battlefield {
            game.attach_to(card, enchanted, new_zcc);
        }
    }
    Some(())
}
