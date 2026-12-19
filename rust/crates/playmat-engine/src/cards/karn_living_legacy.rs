//! Karn, Living Legacy: "+1: Create a tapped Powerstone token. -1: Pay any amount of mana. Look at that many cards
//! from the top of your library, then put one of those cards into your hand and the rest on the bottom of your library
//! in a random order. -7: You get an emblem with 'Tap an untapped artifact you control: This emblem deals 1 damage to
//! any target.'"

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("KarnLivingLegacy.KarnLivingLegacyEffect", apply)];

/// Pays any amount of generic mana (`ManaUtil.playerPaysXGenericMana`). If X >= 1, looks at the top X cards of your
/// library, puts one into your hand, and puts the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if game.player(you).library.is_empty() {
        return Some(());
    }
    let x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if x > 0 {
        let cost = ManaCost { generic: x as u32, ..ManaCost::default() };
        let before = game.clone();
        if !pay_mana(game, d, you, &cost) {
            if d.stopped() {
                return None;
            }
            *game = before;
            return Some(());
        }
    }
    if log::kept(game) {
        let line = format!("{} pays {{{x}}}.", log::player(you));
        log::inform(game, line);
    }
    if x < 1 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let chosen = loop {
        match ask(game, d, you, &Query::Cards { objs: cards.clone(), required: true }) {
            Answer::Obj(o) if cards.contains(&o) => break o,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if game.obj(chosen).zone == Zone::Library {
        game.move_to(chosen, Zone::Hand);
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| *c != chosen && game.obj(*c).zone == Zone::Library).collect();
    if !put_cards(game, d, you, &rest, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
