//! Decree of Justice: "When you cycle Decree of Justice, you may pay {X}. If you do, create X 1/1 white Soldier
//! creature tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("DecreeOfJustice.DecreeOfJusticeCycleEffect", apply).tokens(&["SoldierToken"])];

/// asks whether to pay {X}, prompts for X with rollback on unpaid mana, and creates that many Soldier tokens
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {X} to create X tokens?")? {
        return Some(());
    }
    let want_to_pay = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Bool(false) => {
                return Some(());
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let paid = if want_to_pay > 0 {
        let cost = ManaCost { generic: want_to_pay as u32, ..ManaCost::default() };
        let ok = pay_mana(game, d, you, &cost);
        if d.stopped() {
            return None;
        }
        ok
    } else {
        true
    };
    if !paid {
        return Some(());
    }
    if log::kept(game) {
        log::inform(game, format!("{} pays {{{want_to_pay}}}.", log::player(you)));
    }
    if want_to_pay > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], want_to_pay);
    }
    Some(())
}
