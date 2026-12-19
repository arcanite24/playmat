//! Arboreal Alliance: "When Arboreal Alliance enters the battlefield, create an X/X green Treefolk creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ArborealAlliance.ArborealAllianceEffect", apply).tokens(&["SylvanOfferingTreefolkToken"]),
];

/// Create an X/X green Treefolk creature token using the X paid to cast this enchantment.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(mut token) = cx.tokens.first().cloned() else {
        return Some(());
    };
    let x = cx.item.x;
    token.power = x;
    token.toughness = x;
    cx.create_tokens(game, d, &token, 1);
    Some(())
}
