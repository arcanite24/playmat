//! Arthur, Marigold Knight: "Haste. Whenever Arthur, Marigold Knight and at least one other creature attack, look at
//! the top six cards of your library. You may put a creature card from among them onto the battlefield tapped and
//! attacking. Put the rest on the bottom of your library in a random order. Return that creature to its owner's
//! hand at end of combat."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ArthurMarigoldKnight.ArthurMarigoldKnightTriggeredAbility",
        "new AttacksTriggeredAbility(new ArthurMarigoldKnightEffect(), false)",
        with_another_attacker,
    ),
    Handler::effect("ArthurMarigoldKnight.ArthurMarigoldKnightEffect", apply),
];

fn with_another_attacker(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability && r.from_delayed == item.from_delayed)
    {
        return true;
    }
    let total_attackers = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).attacking.is_some())
        .count();
    total_attackers >= 2 && game.obj(item.card).attacking.is_some()
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(6).copied().collect();
    let creatures: Vec<ObjId> = top.iter().copied().filter(|&c| game.obj(c).is(CardType::Creature)).collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &top, &creatures, 0, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        if !put_cards(game, d, you, &[card], crate::card::PutCards::BattlefieldTapped) {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            let defender = game.opponent(you);
            let pw = choose_defender(game, d, you, defender)?;
            let o = game.obj_mut(card);
            o.attacking = Some(defender);
            o.attacking_pw = pw;
            join_combat(game, card);
            let card_zcc = game.obj(card).zcc;
            let delayed = Delayed {
                rule: "Return that creature to its owner's hand at end of combat.".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::ReturnToHandTargetEffect],
                source_zcc: cx.source.1,
                fixed: vec![(card, card_zcc)],
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_end_of_combat.push(StackItem {
                delayed: Some(Arc::new(delayed)),
                ..StackItem::spell(cx.source_id(), you)
            });
            if d.stopped() {
                return None;
            }
        }
    }
    let rest: Vec<ObjId> = top.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    put_on_library(game, d, you, &rest, false, false).then_some(())
}
