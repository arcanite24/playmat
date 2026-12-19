//! Florian, Voldaren Scion: "At the beginning of your postcombat main phase, look at the top X cards of your library,
//! where X is the total amount of life your opponents lost this turn. Exile one of those cards and put the rest on the
//! bottom of your library in a random order. You may play the exiled card this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FlorianVoldarenScion.FlorianVoldarenScionEffect", apply)];

/// Looks at the top X cards (total life lost by opponents this turn), exiles one (auto-picking if only one) playable
/// this turn, and puts the rest on the bottom of the library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let life_lost: i32 = (0..game.seats()).filter(|p| *p != you).map(|p| game.player(p).life_lost).sum();
    if life_lost <= 0 {
        return Some(());
    }
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(life_lost as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let chosen = if cards.len() == 1 {
        cards[0]
    } else {
        let picks = choose_cards(game, d, you, &cards, &cards, 1, 1, "exile")?;
        let Some(&c) = picks.first() else { return Some(()) };
        c
    };
    cards.retain(|&c| c != chosen);
    game.move_to(chosen, Zone::Exile);
    if game.obj(chosen).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(chosen);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.cast_only = false;
        o.any_mana = false;
    }
    if !cards.is_empty() {
        put_cards(game, d, you, &cards, crate::card::PutCards::BottomRandom);
    }
    Some(())
}
