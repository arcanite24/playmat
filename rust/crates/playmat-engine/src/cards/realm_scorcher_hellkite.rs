//! Realm-Scorcher Hellkite: "When Realm-Scorcher Hellkite enters, if it was bargained, add four mana in any
//! combination of colors." (`AddManaInAnyCombinationEffect(4)`)

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RealmScorcherHellkite.AddManaInAnyCombinationEffect", add_mana).args(&["int"])];

/// `AddManaInAnyCombinationEffect(amount)`: `getMultiAmount` over W, U, B, R, G (all on W by default).
fn add_mana(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = cx.arg_int(0)?.max(0);
    if n == 0 {
        return Some(());
    }
    let you = cx.controller();
    let mut defaults = vec![0; 5];
    defaults[0] = n;
    let values = multi_amount(game, d, you, defaults, vec![(0, n); 5], (n, n), (None, Vec::new()))?;
    let mut colored = [0u32; 5];
    for (k, v) in values.into_iter().enumerate().take(5) {
        colored[k] = v.max(0) as u32;
    }
    let e = EffectDef::BasicManaEffect { colored, colorless: 0, until_end_of_turn: false };
    cx.run_on(game, d, &[e], Vec::new());
    Some(())
}
