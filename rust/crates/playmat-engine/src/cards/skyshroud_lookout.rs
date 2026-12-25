//! Skyshroud Lookout: "Reach. When Skyshroud Lookout enters the battlefield, seek an Elf card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SkyshroudLookout.SkyshroudLookoutEffect", apply)];

/// Puts a random Elf card from the controller's library into their hand without shuffling.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let matches: Vec<ObjId> =
        game.player(you).library.iter().copied().filter(|&id| game.has_subtype(id, "Elf")).collect();
    if matches.is_empty() {
        return Some(());
    }
    let idx = if matches.len() > 1 { game.rng.next_int_bound(matches.len() as i32) as usize } else { 0 };
    let card = matches[idx];
    game.move_to(card, Zone::Hand);
    Some(())
}
