//! Mairsil, the Pretender: "When Mairsil, the Pretender enters, you may exile an artifact or creature card from your
//! hand or graveyard and put a cage counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MairsilThePretender.MairsilThePretenderExileEffect", apply)];

/// Lets you exile up to one artifact or creature card from your hand or graveyard and put a cage counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let from_hand = choose_use(game, d, you, "Exile a card from your hand? (No = from graveyard)")?;
    let pool: Vec<ObjId> = if from_hand {
        game.player(you)
            .hand
            .iter()
            .copied()
            .filter(|&c| game.obj(c).is(CardType::Artifact) || game.obj(c).is(CardType::Creature))
            .collect()
    } else {
        game.player(you)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.obj(c).is(CardType::Artifact) || game.obj(c).is(CardType::Creature))
            .collect()
    };
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &pool, &pool, 0, 1, &rule)?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let expected = if from_hand { Zone::Hand } else { Zone::Graveyard };
    if game.obj(card).zone != expected {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).add_counters("cage", 1);
    }
    Some(())
}
