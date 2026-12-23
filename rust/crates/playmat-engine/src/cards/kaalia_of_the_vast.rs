//! Kaalia of the Vast: "Whenever Kaalia of the Vast attacks an opponent, you may put an Angel, Demon, or Dragon
//! creature card from your hand onto the battlefield tapped and attacking that opponent."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "KaaliaOfTheVast.KaaliaOfTheVastAttacksAbility",
        "new AttacksTriggeredAbility(new KaaliaOfTheVastEffect(), false)",
        attacks_opponent,
    ),
    Handler::effect("KaaliaOfTheVast.KaaliaOfTheVastEffect", apply),
];

fn attacks_opponent(game: &Game, t: &StackItem) -> bool {
    game.obj(t.card).attacking.is_some()
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(defender) = game.obj(cx.source_id()).attacking else {
        return Some(());
    };
    if !choose_use(
        game,
        d,
        you,
        "Put an Angel, Demon, or Dragon creature card from your hand onto the battlefield tapped and attacking?",
    )? {
        return Some(());
    }
    let hand = game.player(you).hand.clone();
    let candidates: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&id| {
            let def = &game.obj(id).def;
            def.is(CardType::Creature)
                && (def.has_subtype("Angel") || def.has_subtype("Demon") || def.has_subtype("Dragon"))
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &hand,
        &candidates,
        1,
        1,
        "Angel, Demon, or Dragon creature card",
    )?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if !put_cards(game, d, you, &[card], PutCards::BattlefieldTapped) {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        game.obj_mut(card).attacking = Some(defender);
    }
    Some(())
}
