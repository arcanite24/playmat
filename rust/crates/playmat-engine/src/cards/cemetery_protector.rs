//! Cemetery Protector: "When Cemetery Protector enters, exile a card from a graveyard. Whenever you play a land or
//! cast a spell, if it shares a card type with the exiled card, create a 1/1 white Human creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CemeteryProtector.CemeteryProtectorEffect", apply),
    Handler::trigger(
        "CemeteryProtector.CemeteryProtectorTriggeredAbility",
        "new PlayLandOrCastSpellTriggeredAbility(new CreateTokenEffect(new HumanToken()))",
        shares_card_type,
    ),
];

/// Choose a card from any graveyard (not targeted) and exile it into this permanent's exile zone
/// (`CardUtil.getExileZoneId(game, source.getSourceId(), source.getStackMomentSourceZCC())`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can: Vec<ObjId> = (0..game.seats()).flat_map(|p| game.player(p).graveyard.clone()).collect();
    if can.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&card) = choose_cards(game, d, you, &can, &can, 1, 1, &rule)?.first() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some(cx.source);
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

/// Checks Java's `CemeteryProtectorTriggeredAbility.checkInterveningIfClause`: the land played (if still on the
/// battlefield) or the spell cast (or its LKI on the stack) shares at least one card type with a card still in this
/// permanent's exile zone.
fn shares_card_type(game: &Game, item: &StackItem) -> bool {
    let Some((_, zcc)) = item.ability else { return false };
    let zone = (item.card, zcc);
    let exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            game.obj(c).exiled_with == Some(zone)
                || game.exiled_for_source.iter().any(|&(s, z, o)| s == zone.0 && z == zone.1 && o == c)
        })
        .collect();
    if exiled.is_empty() {
        return false;
    }
    if let Some(land) = item.entering {
        if game.obj(land).zone != Zone::Battlefield {
            return false;
        }
        return exiled
            .iter()
            .any(|&c| game.obj(c).def.types.iter().any(|t| game.has_type(land, *t)));
    }
    if let Some(spell) = item.cast_spell {
        let obj = game.obj(spell);
        let types = if obj.zone == Zone::Stack {
            &obj.def.types
        } else {
            &obj.lki_def.as_ref().unwrap_or(&obj.def).types
        };
        return exiled
            .iter()
            .any(|&c| game.obj(c).def.types.iter().any(|t| types.contains(t)));
    }
    false
}
