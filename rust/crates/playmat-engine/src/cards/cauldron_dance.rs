//! Cauldron Dance: "Cast this spell only during combat. Return target creature card from your graveyard to the
//! battlefield. That creature gains haste. Return it to your hand at the beginning of the next end step. You may put
//! a creature card from your hand onto the battlefield. That creature gains haste. Its controller sacrifices it at the
//! beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect(
        "CauldronDance.CauldronDanceReturnFromGraveyardToBattlefieldTargetEffect",
        return_from_graveyard,
    ),
    Handler::effect("CauldronDance.CauldronDancePutCreatureFromHandOntoBattlefieldEffect", put_from_hand),
];

/// Returns target creature card from graveyard to battlefield, grants it haste, and sets a delayed trigger to return
/// it to hand at the beginning of the next end step.
fn return_from_graveyard(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    put_onto_battlefield(game, d, card, you);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: card,
        zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, return that creature to your hand.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Optionally puts a creature card from hand onto the battlefield, grants it haste, and sets a delayed trigger to
/// sacrifice it at the beginning of the next end step.
fn put_from_hand(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Put a creature card from your hand onto the battlefield?")? {
        return Some(());
    }
    let creatures: Vec<ObjId> =
        game.player(you).hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let name = game.obj(card).name().to_string();
    put_onto_battlefield(game, d, card, you);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: card,
        zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    let delayed = crate::state::Delayed {
        rule: format!("sacrifice {name}"),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::SacrificeTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
