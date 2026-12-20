//! Bounty of Skemfar: "Reveal the top six cards of your library. You may put a land card from among them onto the
//! battlefield tapped and an Elf card from among them into your hand. Put the rest on the bottom of your library in a
//! random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BountyOfSkemfar.BountyOfSkemfarEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = game.player(you).library.iter().copied().take(6).collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    }
    let lands: Vec<ObjId> = cards.iter().copied().filter(|c| game.has_type(*c, CardType::Land)).collect();
    if !cards.is_empty() {
        game.set_card_prompt("Choose a land card to put onto the battlefield tapped", &cards);
        let chosen = choose_cards(game, d, you, &cards, &lands, 0, 1, "");
        game.card_prompt = None;
        if let Some(&land) = chosen?.first() {
            if !put_cards(game, d, you, &[land], crate::card::PutCards::BattlefieldTapped) {
                return None;
            }
        }
    }
    cards.retain(|c| game.obj(*c).zone == Zone::Library);
    let elves: Vec<ObjId> = cards.iter().copied().filter(|c| game.has_subtype(*c, "Elf")).collect();
    if !cards.is_empty() {
        game.set_card_prompt("Choose an Elf card to put into your hand", &cards);
        let chosen = choose_cards(game, d, you, &cards, &elves, 0, 1, "");
        game.card_prompt = None;
        if let Some(&elf) = chosen?.first() {
            game.move_to(elf, Zone::Hand);
        }
    }
    cards.retain(|c| game.obj(*c).zone == Zone::Library);
    if !put_on_library(game, d, you, &cards, false, false) {
        return None;
    }
    Some(())
}
