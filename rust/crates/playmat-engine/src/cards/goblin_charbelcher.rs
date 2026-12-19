//! Goblin Charbelcher: "{3}, {T}: Reveal cards from the top of your library until you reveal a land card. Goblin
//! Charbelcher deals damage equal to the number of nonland cards revealed this way to any target. If the revealed
//! land card was a Mountain, Goblin Charbelcher deals double that damage instead. Put the revealed cards on the
//! bottom of your library in any order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinCharbelcher.GoblinCharbelcherEffect", apply)];

/// Reveals from the top until a land card, deals damage equal to the nonland count (doubled for a Mountain) to the
/// target, then puts the revealed cards on the bottom in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut cards: Vec<ObjId> = Vec::new();
    let mut land_found = false;
    let mut is_mountain = false;
    for &c in &game.player(you).library {
        cards.push(c);
        if game.obj(c).def.is(CardType::Land) {
            land_found = true;
            if game.obj(c).def.has_subtype("Mountain") {
                is_mountain = true;
            }
            break;
        }
    }
    if !cards.is_empty() {
        let zcc = game.obj(src).zcc;
        let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    let mut damage = cards.len() as i32 - i32::from(land_found);
    if is_mountain {
        damage *= 2;
    }
    if let Some(t) = cx.target(0) {
        deal_damage(game, src, t, damage, false);
    }
    if !put_cards(game, d, you, &cards, PutCards::BottomAny) {
        return None;
    }
    Some(())
}
