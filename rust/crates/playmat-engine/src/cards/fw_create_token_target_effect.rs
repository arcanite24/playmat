//! `CreateTokenTargetEffect`: the targeted player creates tokens (handles the 4-argument overload with
//! optional tapped and attacking flags that `transpile.py` does not emit directly).

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("CreateTokenTargetEffect", apply)
    .args(&[
        "one_of:new WarriorToken()|new InklingToken()|new ZombieToken()|new SquirrelToken()",
        "int_or_amount",
        "bool",
        "bool",
    ])
    .tokens(&["WarriorToken", "InklingToken", "ZombieToken", "SquirrelToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let token_idx = match cx.args.first().map(String::as_str) {
        Some("new WarriorToken()") => 0,
        Some("new InklingToken()") => 1,
        Some("new ZombieToken()") => 2,
        Some("new SquirrelToken()") => 3,
        _ => return Some(()),
    };
    let Some(token) = cx.tokens.get(token_idx) else { return Some(()) };
    let amount = match cx.args.get(1) {
        Some(_) => cx.arg_int(1).or_else(|| cx.arg_amount(game, 1)).unwrap_or(1),
        None => 1,
    };
    if amount <= 0 {
        return Some(());
    }
    let tapped = cx.args.get(2).is_some_and(|s| s == "true");
    let attacking = cx.args.get(3).is_some_and(|s| s == "true");
    let Some(player) = cx.player(0) else { return Some(()) };
    let e = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: Amount::Fixed(amount),
        tapped_and_attacking: tapped && attacking,
        tapped,
        attacking,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run_as(game, d, &[e], player);
    if d.stopped() {
        return None;
    }
    Some(())
}
