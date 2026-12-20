//! Cass, Hand of Vengeance: "Whenever Cass or another creature you control dies, if it was enchanted or equipped,
//! return any number of Aura cards that were attached to it from your graveyard to the battlefield attached to target
//! creature, then attach any number of Equipment that were attached to it to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CassHandOfVengeance.CassHandOfVengeanceEffect", apply),
    Handler::condition("CassHandOfVengeance.CassHandOfVengeanceCondition", was_enchanted_or_equipped),
];

/// Intervening-if check: whether the dying creature had an enchantment or Equipment attached to it.
fn was_enchanted_or_equipped(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let Some((dying, _)) = game.resolving_item.as_ref().and_then(|i| i.died) else {
        return false;
    };
    game.obj(dying).lki_attachments.iter().any(|(a, _)| {
        let o = game.obj(*a);
        let lki = o.lki_def.as_ref().unwrap_or(&o.def);
        lki.types.contains(&CardType::Enchantment) || lki.subtypes.iter().any(|s| s == "Equipment")
    })
}

/// Checks whether an Aura card can legally attach to `to`.
fn can_attach(game: &Game, you: Seat, card: ObjId, to: ObjId) -> bool {
    game.obj(card).def.spell.targets.iter().any(|t| match t {
        TargetDef::TargetPermanent { filter, .. } => game.filter_matches(filter, you, Some(card), to),
        t => possible_targets(game, you, t, Some(card)).1.contains(&to),
    })
}

/// Returns chosen Aura cards that were attached to the dying creature from the controller's graveyard attached to
/// target creature, then attaches chosen Equipment that were attached to it to that creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some((dying, _)) = cx.item.died else {
        return Some(());
    };
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_zcc = game.obj(target).zcc;
    let attachments = game.obj(dying).lki_attachments.clone();
    let mut valid_auras: Vec<ObjId> = Vec::new();
    let mut valid_equipment: Vec<ObjId> = Vec::new();

    for (att_id, att_zcc) in attachments {
        let is_enchantment;
        let is_equipment;
        let in_gy;
        let on_bf_same;
        {
            let o = game.obj(att_id);
            let lki = o.lki_def.as_ref().unwrap_or(&o.def);
            is_enchantment = lki.types.contains(&CardType::Enchantment);
            is_equipment = lki.subtypes.iter().any(|s| s == "Equipment");
            in_gy = o.zone == Zone::Graveyard && game.player(you).graveyard.contains(&att_id);
            on_bf_same = o.zone == Zone::Battlefield && o.zcc == att_zcc;
        }
        if is_enchantment {
            if in_gy
                && game.obj(att_id).def.subtypes.iter().any(|s| s == "Aura")
                && can_attach(game, you, att_id, target)
            {
                valid_auras.push(att_id);
            }
        } else if is_equipment && on_bf_same {
            valid_equipment.push(att_id);
        }
    }

    let rule = item_rule(game, cx.item);
    if !valid_auras.is_empty() {
        let chosen = choose_cards(game, d, you, &valid_auras, &valid_auras, 0, valid_auras.len(), &rule)?;
        for c in chosen {
            if game.obj(target).zone != Zone::Battlefield {
                break;
            }
            game.attach_entering = Some((c, target, target_zcc));
            put_onto_battlefield(game, d, c, you);
            game.attach_entering = None;
            if game.obj(c).zone == Zone::Battlefield
                && game.obj(target).zone == Zone::Battlefield
                && game.attached(c) != Some(target)
            {
                game.attach_to(c, target, target_zcc);
            }
        }
    }

    if !valid_equipment.is_empty() && game.obj(target).zone == Zone::Battlefield {
        let chosen =
            choose_cards(game, d, you, &valid_equipment, &valid_equipment, 0, valid_equipment.len(), &rule)?;
        for eq in chosen {
            if game.obj(eq).zone == Zone::Battlefield && game.obj(target).zone == Zone::Battlefield {
                game.attach_to(eq, target, target_zcc);
            }
        }
    }
    Some(())
}
