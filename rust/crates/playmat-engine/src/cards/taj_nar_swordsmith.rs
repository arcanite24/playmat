//! Taj-Nar Swordsmith: "When Taj-Nar Swordsmith enters, you may pay {X}. If you do, search your library for an
//! Equipment card with mana value X or less, put that card onto the battlefield, then shuffle."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("TajNarSwordsmith.TajNarSwordsmithEffect", apply)];

/// Asks whether to pay {X}; if yes, pays generic mana X (without rolling back tapped lands on failure), searches
/// the library for an Equipment card with mana value X or less, puts it onto the battlefield, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Do you want to pay {X} to search and put Equipment?")? {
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
    let mut paid = x;
    if x > 0 {
        let cost = ManaCost { generic: x as u32, ..ManaCost::default() };
        if !pay_mana(game, d, you, &cost) {
            if d.stopped() {
                return None;
            }
            paid = 0;
        }
    }
    if log::kept(game) {
        let line = format!("{} pays {{{paid}}}.", log::player(you));
        log::inform(game, line);
    }
    let lib = game.player(you).library.clone();
    let matching: Vec<ObjId> = lib
        .iter()
        .copied()
        .filter(|&c| {
            game.has_subtype(c, "Equipment") && game.obj(c).def.mana_value() as i32 <= paid
        })
        .collect();
    let chosen = if !lib.is_empty() {
        choose_cards(game, d, you, &lib, &matching, 0, 1, "Equipment card")?
    } else {
        Vec::new()
    };
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
        return None;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
