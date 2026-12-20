//! The Infamous Cruelclaw: "Whenever The Infamous Cruelclaw deals combat damage to a player, exile cards from the
//! top of your library until you exile a nonland card. You may cast that card by discarding a card rather than paying
//! its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheInfamousCruelclaw.InfamousCruelclawEffect", apply)];

/// Exiles cards from the top of your library until a nonland card is exiled, then offers to cast it by discarding a
/// card instead of paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    if library.is_empty() {
        return Some(());
    }
    for card in library {
        game.move_to(card, Zone::Exile);
        if game.obj(card).is(CardType::Land) {
            continue;
        }
        let full = game.obj(card).def.clone();
        let parts: Vec<(usize, Arc<CardDef>)> =
            castable_parts(&full).into_iter().filter(|(_, p)| !p.is(CardType::Land)).collect();
        if parts.is_empty() {
            break;
        }
        let names: Vec<String> = parts.iter().map(|(_, p)| p.name.clone()).collect();
        let message = format!("Cast spell by discarding a card instead of mana ({})?", names.join(" or "));
        if !choose_use(game, d, you, &message)? {
            break;
        }
        let options = free_cast_choices(&full, &parts);
        let pick = if options.len() == 1 {
            options[0]
        } else {
            match ask(game, d, you, &Query::ChooseAbility { source: card, abilities: options.clone() }) {
                Answer::Ability(o, k) if o == card && options.contains(&k) => k,
                Answer::Stop => return None,
                _ => break,
            }
        };
        let before = game.clone();
        let o = game.obj_mut(card);
        if !full.room.is_empty() {
            o.adventurer = Some(full.clone());
            o.def = full.room[pick].clone();
            o.room_cast = Some(pick);
        } else if let Some(back) = full.back.clone().filter(|_| pick == 1) {
            o.front = Some(full.clone());
            o.def = back;
        } else if let Some(adventure) = full.adventure.clone().filter(|_| pick == 0) {
            o.adventurer = Some(full.clone());
            o.def = adventure;
        }
        game.cast_permit = Some((
            card,
            PlayWay {
                mana: Some(crate::card::ManaCost::default()),
                costs: vec![CostDef::DiscardCardCost {
                    filter: crate::card::Filter::default(),
                    amount: 1,
                    different_names: false,
                    random: false,
                }],
            },
        ));
        if !cast_free(game, d, you, card) {
            *game = before;
        }
        game.cast_permit = None;
        if d.stopped() {
            return None;
        }
        break;
    }
    Some(())
}
