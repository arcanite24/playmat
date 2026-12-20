//! Treacherous Urge: "Target opponent reveals their hand. You may put a creature card from it onto the battlefield
//! under your control. That creature gains haste. Sacrifice it at the beginning of the next end step."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("TreacherousUrge.TreacherousUrgeEffect", apply)];

/// Target opponent reveals their hand; the controller may put a creature card from it onto the battlefield under
/// their control with haste and a delayed trigger to sacrifice it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.obj(c).def.is(CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &creatures, 0, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    let name = game.obj(card).name().to_string();
    if !put_cards(game, d, you, &[card], PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: card,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
        let delayed = Delayed {
            rule: format!("At the beginning of the next end step, sacrifice {name}."),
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
    }
    Some(())
}
