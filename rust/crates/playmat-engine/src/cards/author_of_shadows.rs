//! Author of Shadows: "When this creature enters, exile all opponents' graveyards. Choose a nonland card exiled this
//! way. You may cast that card for as long as it remains exiled, and you may spend mana as though it were mana of any
//! color to cast that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AuthorOfShadows.AuthorOfShadowsEffect", apply)];

/// Exiles all cards from all opponents' graveyards, then lets the controller choose a nonland card exiled this way to
/// cast for as long as it remains exiled with mana of any color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(controller) {
        cards.extend(game.player(opp).graveyard.iter().copied());
    }
    if cards.is_empty() {
        return Some(());
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    cards.retain(|&c| game.obj(c).zone == Zone::Exile);
    if cards.is_empty() {
        return Some(());
    }
    let nonland: Vec<ObjId> =
        cards.iter().copied().filter(|&c| !game.has_type(c, crate::card::CardType::Land)).collect();
    if nonland.is_empty() {
        return Some(());
    }
    game.set_card_prompt("Choose a nonland card exiled this way", &cards);
    let picked = choose_cards(game, d, controller, &cards, &nonland, 1, 1, "");
    game.card_prompt = None;
    let picked = picked?;
    if let Some(&card) = picked.first() {
        let o = game.obj_mut(card);
        o.may_play = Some((controller, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = true;
        o.cast_only = true;
    }
    Some(())
}
