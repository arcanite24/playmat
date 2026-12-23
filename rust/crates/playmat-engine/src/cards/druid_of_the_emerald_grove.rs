//! Druid of the Emerald Grove: "When Druid of the Emerald Grove enters the battlefield, search your library for up
//! to two basic land cards and reveal them, then roll a d20. 1-9: Put those cards into your hand, then shuffle.
//! 10-19: Put one of those cards onto the battlefield tapped and the other into your hand, then shuffle. 20: Put those
//! cards onto the battlefield tapped, then shuffle."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("DruidOfTheEmeraldGrove.DruidOfTheEmeraldGroveEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LANDS"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = &cx.filters[0];
    let mut cards = search_library(game, d, you, filter, 0, 2, cx.source_id())?;
    if log::kept(game) && !cards.is_empty() {
        let names: Vec<String> = cards.iter().map(|&c| game.obj(c).name().to_string()).collect();
        log::inform(game, format!("{} reveals {}", log::player(you), names.join(", ")));
    }
    let roll = roll_die(game, you, 20, cx.source_id());
    if roll >= 1 && roll <= 9 {
        for c in cards {
            game.move_to(c, Zone::Hand);
        }
    } else if roll >= 10 && roll <= 19 {
        if !cards.is_empty() {
            let chosen_bf = if cards.len() == 1 {
                cards.remove(0)
            } else {
                let picked = choose_cards(game, d, you, &cards, &cards, 1, 1, "basic land to put onto the battlefield tapped")?;
                let id = picked.first().copied().unwrap_or(cards[0]);
                cards.retain(|&c| c != id);
                id
            };
            if !put_cards(game, d, you, &[chosen_bf], PutCards::BattlefieldTapped) {
                return None;
            }
        }
        for c in cards {
            game.move_to(c, Zone::Hand);
        }
    } else if roll >= 20 {
        if !cards.is_empty() && !put_cards(game, d, you, &cards, PutCards::BattlefieldTapped) {
            return None;
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
