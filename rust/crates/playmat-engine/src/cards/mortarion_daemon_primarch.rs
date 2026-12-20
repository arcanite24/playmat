//! Mortarion, Daemon Primarch: "Flying. Primarch of the Death Guard - At the beginning of your end step, you may pay
//! {X}. If you do, create X 2/2 black Astartes Warrior creature tokens with menace. X can't be greater than the amount
//! of life you lost this turn."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("MortarionDaemonPrimarch.MortarionDaemonPrimarchEffect", apply)
    .tokens(&["BlackAstartesWarriorToken"])];

/// Lets the controller pay up to the life they lost this turn as generic mana, then creates that many Astartes
/// Warrior tokens. Does not roll back tapped lands if the payment fails.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let life_lost = game.player(you).life_lost;
    if life_lost < 1 {
        return Some(());
    }
    let x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: life_lost }) {
            Answer::Int(n) if (0..=life_lost).contains(&n) => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if x > 0 {
        let cost = ManaCost { generic: x as u32, ..ManaCost::default() };
        if !pay_mana(game, d, you, &cost) {
            if d.stopped() {
                return None;
            }
            return Some(());
        }
    }
    if log::kept(game) {
        log::inform(game, format!("{} pays {{{x}}}.", log::player(you)));
    }
    if x > 0 {
        let Some(token) = cx.tokens.first() else {
            return Some(());
        };
        cx.create_tokens(game, d, token, x);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
