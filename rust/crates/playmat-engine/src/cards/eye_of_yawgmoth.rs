//! Eye of Yawgmoth: "{3}, {T}, Sacrifice a creature: Reveal a number of cards from the top of your library equal to
//! the sacrificed creature's power. Put one into your hand and exile the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EyeOfYawgmoth.EyeOfYawgmothEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if cx.item.sacrificed.is_empty() {
        return Some(());
    }
    let power = cx.item.sacrificed_stats[0];
    if power <= 0 {
        return Some(());
    }
    let mut cards: Vec<ObjId> = game.player(controller).library.iter().take(power as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    if log::kept(game) {
        let names: Vec<String> = cards.iter().map(|&c| log::object(game, c)).collect();
        log::inform(game, format!("{} reveals {}", log::player(controller), names.join(", ")));
    }
    game.set_card_prompt("Choose a card to put into your hand", &cards);
    let picked = choose_cards(game, d, controller, &cards, &cards, 1, 1, "card to put into your hand");
    game.card_prompt = None;
    let picked = picked?;
    if let Some(&card) = picked.first() {
        game.move_to(card, Zone::Hand);
        cards.retain(|&c| c != card);
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
    }
    Some(())
}
