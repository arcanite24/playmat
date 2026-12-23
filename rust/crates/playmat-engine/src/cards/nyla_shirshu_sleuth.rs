//! Nyla, Shirshu Sleuth: "When Nyla enters, exile up to one target creature card from your graveyard. If you do, you
//! lose X life and create X Clue tokens, where X is that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NylaShirshuSleuth.NylaShirshuSleuthEffect", apply).tokens(&["ClueArtifactToken"]),
    Handler::predicate("NylaShirshuSleuth.NylaShirshuSleuthPredicate", exiled_with_source),
];

/// Matches cards currently in exile that were exiled by this permanent.
fn exiled_with_source(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    game.obj(id).zone == Zone::Exile && game.obj(id).exiled_with == Some((src, game.obj(src).zcc))
}

/// Exiles the targeted creature card from the controller's graveyard (linked to this source via `exiled_with`), then
/// if its mana value is positive, the controller loses that much life and creates that many Clue tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let mv = game.obj(card).def.mana_value() as i32;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some(cx.source);
    }
    if mv > 0 {
        lose_life(game, you, mv);
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, mv);
        }
    }
    Some(())
}
