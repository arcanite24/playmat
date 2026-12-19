//! Vulshok Battlemaster: "When this creature enters, attach all Equipment on the battlefield to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VulshokBattlemaster.VulshokBattlemasterEffect", apply)];

/// Attaches every Equipment currently on the battlefield to Vulshok Battlemaster if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let equipment: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.has_subtype(p, "Equipment")).collect();
    for eq in equipment {
        if game.obj(eq).zone == Zone::Battlefield && game.obj(src).zone == Zone::Battlefield && game.obj(src).zcc == zcc {
            game.attach_to(eq, src, zcc);
        }
    }
    Some(())
}
