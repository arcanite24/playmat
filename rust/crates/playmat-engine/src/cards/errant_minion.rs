//! Errant Minion: "At the beginning of the upkeep of enchanted creature's controller, that player may pay any amount
//! of mana. Errant Minion deals 2 damage to that player. Prevent X of that damage, where X is the amount of mana that
//! player paid this way."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("ErrantMinion.ErrantMinionEffect", apply)];

/// Asks the enchanted creature's controller to pay X generic mana, adds a prevention shield for X, then deals 2 damage.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let enchanted = game.attached(src).or_else(|| game.obj(src).lki_attached_to.map(|(id, _)| id));
    let Some(creature) = enchanted else { return Some(()) };
    let seat = game.obj(creature).controller;
    if game.player(seat).lost {
        return Some(());
    }
    let x = loop {
        match ask(game, d, seat, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let mut paid = 0;
    if x > 0 {
        let cost = ManaCost { generic: x as u32, ..ManaCost::default() };
        if pay_mana(game, d, seat, &cost) {
            paid = x;
        } else if d.stopped() {
            return None;
        }
    }
    if paid > 0 {
        if log::kept(game) {
            log::inform(game, format!("{} pays {{{paid}}}.", log::player(seat)));
        }
        game.prevent_to_target.push((Target::Player(seat), 0, paid, false, src));
    }
    deal_damage(game, src, Target::Player(seat), 2, false);
    Some(())
}
