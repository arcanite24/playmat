//! Dance with Calamity: "Shuffle your library. As many times as you choose, you may exile the top card of your
//! library. If the total mana value of the cards exiled this way is 13 or less, you may cast any number of spells
//! from among those cards without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DanceWithCalamity.DanceWithCalamityEffect", apply)];

/// Exiles cards from the top of your library as many times as you choose; if their total mana value is 13 or less,
/// lets you cast any number of spells from among them without paying their mana costs.
/// Note: XMage Java omits the shuffle before exiling, so we match XMage behavior and RNG order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    while !game.player(you).library.is_empty() {
        let total_mv: i32 =
            cards.iter().filter(|c| game.obj(**c).zone == Zone::Exile).map(|c| game.obj(*c).def.mana_value() as i32).sum();
        let message = format!("Exile the top card of your library? (Current total mana value is {total_mv})");
        if !choose_use(game, d, you, &message)? {
            break;
        }
        let card = *game.player(you).library.first()?;
        game.move_to(card, Zone::Exile);
        cards.push(card);
    }
    cards.retain(|c| game.obj(*c).zone == Zone::Exile);
    let total_mv: i32 = cards.iter().map(|c| game.obj(*c).def.mana_value() as i32).sum();
    if total_mv <= 13 {
        super::etali_primal_storm::cast_multiple_for_free(game, d, cx, you, cards)?;
    }
    Some(())
}
