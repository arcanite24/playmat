//! `EndureSourceEffect(amount[, selfText])`: "<this> endures N" (Krumar Initiate,
//! Inspirited Vanguard, Fortress Kin-Guard, etc.).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EndureSourceEffect", apply)
    .args(&["int_or_amount", "text"])
    .tokens(&[
        "NoFlyingSpiritWhite11Token",
        "NoFlyingSpiritWhite22Token",
        "NoFlyingSpiritWhite33Token",
    ])];

/// `EndureSourceEffect.doEndure`: while the source is still on the battlefield, its controller
/// may put `n` +1/+1 counters on it; otherwise the ability's controller creates an `n`/`n`
/// white Spirit token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = cx.arg_int(0).or_else(|| cx.arg_amount(game, 0)).unwrap_or(0);
    if n < 1 {
        return Some(());
    }
    let src = cx.source_id();
    let p = game.obj(src).controller;
    let here = cx.source_on_battlefield(game);
    let add_counters = if here {
        let amount = match n {
            1 => "a".to_string(),
            2 => "two".to_string(),
            3 => "three".to_string(),
            _ => n.to_string(),
        };
        let msg = format!(
            "Put {amount} +1/+1 counter{} on {} or create a {n}/{n} Spirit token?",
            if n > 1 { "s" } else { "" },
            game.obj(src).name()
        );
        ask_choice_bool(game, d, p, msg, "Add counters", "Create token")?
    } else {
        false
    };
    if add_counters {
        put_counters(game, src, "+1/+1", n, cx.controller());
    } else {
        let mut t = cx.tokens[(n.min(3) - 1) as usize].clone();
        if t.power != n {
            t.power = n;
            t.toughness = n;
        }
        cx.run(game, d, &[token_effect(&t, 1)]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
