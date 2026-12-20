//! Lost Hours: "Target player reveals their hand. You choose a nonland card from it. That player puts that card into
//! their library third from the top."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LostHours.LostHoursEffect", apply)];

/// Target player reveals their hand; controller chooses a nonland card and puts it third from the top of its owner's
/// library (or on the bottom if fewer than two cards are in the library).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let matching: Vec<ObjId> =
        hand.iter().copied().filter(|&c| !game.obj(c).def.is(CardType::Land)).collect();
    let chosen = choose_cards(game, d, you, &hand, &matching, 1, 1, "")?;
    if let Some(&c) = chosen.first() {
        if game.obj(c).zone == Zone::Hand {
            let owner = game.obj(c).owner;
            let size = game.player(owner).library.len();
            game.move_to(c, Zone::Library);
            if game.obj(c).zone == Zone::Library && !game.obj(c).token {
                let lib = &mut game.player_mut(owner).library;
                lib.retain(|x| *x != c);
                if size + 1 < 3 {
                    lib.push(c);
                } else {
                    lib.insert(2.min(lib.len()), c);
                }
            }
        }
    }
    Some(())
}
