//! Noxious Vapors: "Each player reveals their hand, chooses one card of each color from it, then discards all other
//! nonland cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NoxiousVapors.NoxiousVaporsEffect", apply)];

/// Each player in turn order starting with the controller reveals their hand, then each chooses one card of each
/// color from it and discards all other nonland cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let seats: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&s| !game.player(s).lost).collect();
    for &p in &seats {
        if log::kept(game) {
            let hand = &game.player(p).hand;
            let names: Vec<String> = hand.iter().map(|c| game.obj(*c).name().to_string()).collect();
            log::inform(game, format!("{} reveals their hand: {}", log::player(p), names.join(", ")));
        }
    }
    let colors = [Color::W, Color::U, Color::B, Color::R, Color::G];
    for p in seats {
        let mut keep: Vec<ObjId> = Vec::new();
        for color in colors {
            let matching: Vec<ObjId> = game
                .player(p)
                .hand
                .iter()
                .copied()
                .filter(|c| game.colors(*c).contains(&color))
                .collect();
            if !matching.is_empty() {
                if let Some(&picked) =
                    choose_cards(game, d, p, &matching, &matching, 1, 1, &item_rule(game, cx.item))?.first()
                {
                    if !keep.contains(&picked) {
                        keep.push(picked);
                    }
                }
            }
        }
        let to_discard: Vec<ObjId> = game
            .player(p)
            .hand
            .iter()
            .copied()
            .filter(|c| !keep.contains(c) && !game.has_type(*c, CardType::Land))
            .collect();
        let discarded = !to_discard.is_empty();
        for c in to_discard {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
            }
        }
        if discarded {
            game.discarded_cards();
        }
    }
    Some(())
}
