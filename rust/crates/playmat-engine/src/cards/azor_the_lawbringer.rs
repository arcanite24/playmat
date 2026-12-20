//! Azor, the Lawbringer: "When Azor, the Lawbringer enters the battlefield, each opponent can't cast instant or
//! sorcery spells during that player's next turn. Whenever Azor attacks, you may pay {X}{W}{U}{U}. If you do, you gain
//! X life and draw X cards."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AzorTheLawbringer.AzorTheLawbringerEntersBattlefieldEffect", enters),
    Handler::effect("AzorTheLawbringer.AzorTheLawbringerAttacksEffect", attacks),
];

/// For each living opponent, forbid instant and sorcery spells during that player's next turn (same pattern as
/// Sphinx's Decree: the turn after this one when it is not theirs, or after their current turn otherwise).
fn enters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for p in 0..game.seats() {
        if p == cx.controller() || game.player(p).lost {
            continue;
        }
        let next = if game.active == Some(p) { game.turn + game.seats() as u32 } else { game.turn + 1 };
        game.player_mut(p).no_instants_sorceries_turn = Some(next);
    }
    Some(())
}

/// Optional attack trigger: pay {X}{W}{U}{U} to gain X life and draw X cards.
fn attacks(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {X}{W}{U}{U}? If you do, you gain X life and draw X cards.")? {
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
    let mut cost = ManaCost::parse("{W}{U}{U}").ok()?;
    cost.generic = cost.generic.saturating_add(x as u32);
    let before = game.clone();
    if !pay_mana(game, d, you, &cost) {
        if d.stopped() {
            return None;
        }
        *game = before;
        return Some(());
    }
    gain_life(game, you, x);
    if x > 0 {
        draw(game, you, x as usize);
    }
    Some(())
}
