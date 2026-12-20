//! Ixhel, Scion of Atraxa: "Corrupted: At the beginning of your end step, each opponent who has three or more poison
//! counters exiles the top card of their library face down. You may look at and play those cards for as long as they
//! remain exiled, and you may spend mana as though it were mana of any color to cast those spells."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("IxhelScionOfAtraxa.IxhelScionOfAtraxaEffect", apply)];

/// Exiles the top card of each corrupted opponent's library face down and lets you play those cards for as long as
/// they remain exiled, spending mana as though it were mana of any color.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(you) {
        let poison: i32 = game
            .player(opp)
            .counters
            .iter()
            .filter(|(k, _)| k == "poison")
            .map(|(_, c)| *c)
            .sum();
        if poison < 3 {
            continue;
        }
        if let Some(&card) = game.player(opp).library.first() {
            cards.push(card);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.may_play = Some((you, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = true;
            o.exiled_face_down = true;
        }
    }
    Some(())
}
