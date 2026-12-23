//! `HeroicDefianceCondition`: the enchanted creature does not share a color with the most common
//! color (or a color tied for most common) among all permanents.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("HeroicDefianceCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let ench = game.obj(source);
    if ench.zone != Zone::Battlefield {
        return false;
    }
    let Some((att, att_zcc)) = ench.attached_to else {
        return false;
    };
    let creature = game.obj(att);
    if creature.zone != Zone::Battlefield || creature.zcc != att_zcc {
        return false;
    }
    let mut counts = [0u32; 5];
    for &id in game.battlefield.iter() {
        for c in game.colors(id) {
            let idx = match c {
                Color::W => 0,
                Color::U => 1,
                Color::B => 2,
                Color::R => 3,
                Color::G => 4,
            };
            counts[idx] += 1;
        }
    }
    let max_count = counts.iter().copied().max().unwrap_or(0);
    if max_count == 0 {
        return true;
    }
    let target_colors = game.colors(att);
    let shares_most_common = target_colors.iter().any(|c| {
        let idx = match c {
            Color::W => 0,
            Color::U => 1,
            Color::B => 2,
            Color::R => 3,
            Color::G => 4,
        };
        counts[idx] == max_count
    });
    !shares_most_common
}
