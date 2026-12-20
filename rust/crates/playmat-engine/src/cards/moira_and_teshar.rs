//! Moira and Teshar: "Whenever you cast a historic spell, return target nonland permanent card from your graveyard to
//! the battlefield. It gains haste. Exile it at the beginning of the next end step. If it would leave the battlefield,
//! exile it instead of putting it anywhere else."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoiraAndTeshar.MoiraAndTesharEffect", apply)];

/// Returns the targeted nonland permanent card from your graveyard to the battlefield, grants it haste, and sets a
/// delayed trigger to exile it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let you = cx.controller();
    if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    Arc::make_mut(&mut game.grants).push(Grant {
        target: card,
        zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    let delayed = Delayed {
        rule: "At the beginning of the next end step, exile that permanent.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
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
