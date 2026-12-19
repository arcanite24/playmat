//! Vault 112: Sadistic Simulation: "III - Pay any amount of {E}. If you paid one or more {E} this way, shuffle your
//! library, then exile that many cards from the top. You may play one of those cards without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "Vault112SadisticSimulation.Vault112SadisticSimulationChapterEffect",
    apply,
)];

/// Lets the controller pay any amount of energy, shuffles their library, exiles that many cards from the top, and
/// lets them play one of those exiled cards without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max_e = energy(game, you);
    let to_pay = if max_e <= 0 {
        0
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 0, max: max_e }) {
                Answer::Int(n) if (0..=max_e).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if to_pay <= 0 {
        return Some(());
    }
    add_energy(game, you, -to_pay);
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    let top: Vec<ObjId> = game.player(you).library.iter().take(to_pay as usize).copied().collect();
    for &c in &top {
        game.move_to(c, Zone::Exile);
    }
    let exiled: Vec<ObjId> = top.into_iter().filter(|c| game.obj(*c).zone == Zone::Exile).collect();
    if exiled.is_empty() {
        return Some(());
    }
    let Some(&card) = choose_cards(game, d, you, &exiled, &exiled, 0, 1, "")?.first() else {
        return Some(());
    };
    if game.obj(card).is(CardType::Land) {
        if can_play_land(game, you) {
            enter_battlefield(game, d, card, you, false);
            game.player_mut(you).lands_played += 1;
            note(game, EventKind::Land, Some(you), Some(card), None, 0);
            land_played_triggers(game, you, card, true);
            if log::kept(game) {
                let line = format!("{} plays {}", log::player(you), log::object(game, card));
                log::inform(game, line);
            }
        }
    } else {
        cast_free(game, d, you, card);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
