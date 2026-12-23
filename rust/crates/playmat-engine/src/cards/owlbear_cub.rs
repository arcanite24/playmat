//! Owlbear Cub: "Mama's Coming - Whenever Owlbear Cub attacks a player who controls eight or more lands, look at the
//! top eight cards of your library. You may put a creature card from among them onto the battlefield tapped and
//! attacking that player. Put the rest on the bottom of your library in a random order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "OwlbearCub.OwlbearCubTriggeredAbility",
        "new AttacksTriggeredAbility(new OwlbearCubEffect(), false)",
        attacks_eight_lands,
    ),
    Handler::effect("OwlbearCub.OwlbearCubEffect", apply),
];

fn attacks_eight_lands(game: &Game, t: &StackItem) -> bool {
    let Some(defender) = game.obj(t.card).attacking else {
        return false;
    };
    let lands = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == defender && game.has_type(id, CardType::Land))
        .count();
    lands >= 8
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(defender) = game.obj(cx.source_id()).attacking else {
        return Some(());
    };
    let top: Vec<ObjId> = game.player(you).library.iter().take(8).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = top
        .iter()
        .copied()
        .filter(|&id| game.obj(id).def.is(CardType::Creature))
        .collect();
    let chosen = choose_cards(
        game,
        d,
        you,
        &top,
        &creatures,
        0,
        1,
        "creature card to put onto the battlefield tapped and attacking",
    )?;
    if let Some(&card) = chosen.first() {
        if !put_cards(game, d, you, &[card], PutCards::BattlefieldTapped) {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            game.obj_mut(card).attacking = Some(defender);
        }
    }
    let rest: Vec<ObjId> = top.into_iter().filter(|&id| game.obj(id).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
