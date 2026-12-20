//! Gelatinous Genesis: "Create X X/X green Ooze creature tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GelatinousGenesis.GelatinousGenesisEffect", apply).tokens(&["OozeToken"])];

/// Creates X X/X green Ooze creature tokens using the spell's announced value of X.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let count = cx.item.x;
    if count <= 0 {
        return Some(());
    }
    let Some(base) = cx.tokens.first() else {
        return Some(());
    };
    let mut token = base.clone();
    token.power = count;
    token.toughness = count;
    cx.create_tokens(game, d, &token, count);
    if d.stopped() {
        return None;
    }
    Some(())
}
