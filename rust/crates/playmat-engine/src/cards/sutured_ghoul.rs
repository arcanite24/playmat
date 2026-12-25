//! Sutured Ghoul: "Trample. As Sutured Ghoul enters, exile any number of creature cards from your graveyard.
//! Sutured Ghoul's power is equal to the total power of the exiled cards and its toughness is equal to their total
//! toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SuturedGhoul.SuturedGhoulEffect", apply),
    Handler::value("SuturedGhoul.SuturedGhoulPowerCount", total_power),
    Handler::value("SuturedGhoul.SuturedGhoulToughnessCount", total_toughness),
];

/// As Sutured Ghoul enters, optionally exiles any number of creature cards from your graveyard and imprints them on
/// this permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let src_name = game.obj(src).name().to_string();
    if game.player(you).graveyard.is_empty() {
        if log::kept(game) {
            log::inform(game, format!("{src_name}: No cards in graveyard."));
        }
        return Some(());
    }
    let creatures: Vec<ObjId> =
        game.player(you).graveyard.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 0, usize::MAX, &rule)?;
    let mut count = 0usize;
    for card in chosen {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                game.obj_mut(card).exiled_with = Some((src, zcc));
                game.exiled_for_source.push((src, zcc, card));
                count += 1;
            }
        }
    }
    if log::kept(game) {
        let msg = if count == 1 { "1 card".to_string() } else { format!("{count} cards") };
        log::inform(game, format!("{src_name}: {} exiled {msg}", log::player(you)));
    }
    Some(())
}

/// Sums the power of all creature cards imprinted on `source` (matches `SuturedGhoulPowerCount`, which iterates
/// `permanent.getImprinted()` without requiring the card to remain in exile).
fn total_power(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let zcc = game.obj(source).zcc;
    game.exiled_for_source
        .iter()
        .filter(|&&(s, sz, _)| s == source && sz == zcc)
        .map(|&(_, _, card)| game.power_toughness(card).0)
        .sum()
}

/// Sums the toughness of all creature cards imprinted on `source`.
fn total_toughness(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let zcc = game.obj(source).zcc;
    game.exiled_for_source
        .iter()
        .filter(|&&(s, sz, _)| s == source && sz == zcc)
        .map(|&(_, _, card)| game.power_toughness(card).1)
        .sum()
}
