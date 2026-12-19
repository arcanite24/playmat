//! Rofellos's Gift: "Reveal any number of green cards in your hand. Return an enchantment card from your graveyard to
//! your hand for each card revealed this way."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("RofellossGift.RofellossGiftEffect", apply)];

/// Reveals any number of green cards in hand, then returns that many enchantment cards from your graveyard to your
/// hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let revealed = if hand.is_empty() {
        Vec::new()
    } else {
        let green: Vec<ObjId> = hand.iter().copied().filter(|&c| game.colors(c).contains(&Color::G)).collect();
        choose_cards(game, d, you, &hand, &green, 0, usize::MAX, "")?
    };
    if revealed.is_empty() {
        return Some(());
    }
    if log::kept(game) {
        for &c in &revealed {
            log::inform(game, format!("{} reveals {}", log::player(you), log::object(game, c)));
        }
    }
    let gy_ench: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Enchantment))
        .collect();
    let n = gy_ench.len().min(revealed.len());
    if n == 0 {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &gy_ench, &gy_ench, n, n, "")?;
    for c in chosen {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
