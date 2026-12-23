//! Cadaverous Bloom: "Exile a card from your hand: Add {B}{B} or {G}{G}."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::mana("CadaverousBloom.CadaverousBloomManaEffect", net, produce)];

/// Parses `Mana.BlackMana(2)` / `Mana.GreenMana(2)` into `(Color, amount)`.
fn mana_kind(cx: &ManaCx) -> Option<(Color, u32)> {
    let raw = cx.args.first()?.trim();
    let (color, rest) = if let Some(r) = raw.strip_prefix("Mana.BlackMana(") {
        (Color::B, r)
    } else if let Some(r) = raw.strip_prefix("Mana.GreenMana(") {
        (Color::G, r)
    } else if let Some(r) = raw.strip_prefix("Mana.WhiteMana(") {
        (Color::W, r)
    } else if let Some(r) = raw.strip_prefix("Mana.BlueMana(") {
        (Color::U, r)
    } else if let Some(r) = raw.strip_prefix("Mana.RedMana(") {
        (Color::R, r)
    } else {
        return None;
    };
    let n = rest.strip_suffix(')')?.trim().parse::<u32>().ok()?;
    Some((color, n))
}

/// `getNetMana`: during playable checks, up to `hand.len() * amount` of that color.
fn net(game: &Game, cx: &ManaCx) -> Mana {
    let Some((color, amount)) = mana_kind(cx) else {
        return Mana::default();
    };
    let count = game.player(cx.seat).hand.len() as u32;
    if count == 0 {
        return Mana::default();
    }
    Mana::of(color, amount.saturating_mul(count))
}

/// `produceMana`: adds `amount` of that color.
fn produce(_game: &mut Game, _d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    let Some((color, amount)) = mana_kind(cx) else {
        return Some(Mana::default());
    };
    Some(Mana::of(color, amount))
}
