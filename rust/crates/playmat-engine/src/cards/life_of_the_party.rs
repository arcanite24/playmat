//! Life of the Party: "When this creature enters, if it's not a token, each opponent creates a token that's a copy of
//! it. The tokens are goaded for the rest of the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LifeOfTheParty.LifeOfThePartyEffect", apply)];

/// Creates a token copy of the source under each living opponent's control and goads each token permanently.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut created: Vec<ObjId> = Vec::new();
    for offset in 1..game.seats() {
        let opp = (you + offset) % game.seats();
        if game.player(opp).lost || !Game::whose("opponent", you, opp) {
            continue;
        }
        let made = token_copy_modified(game, d, src, opp, 1, &|_: &mut CardDef| {});
        if d.stopped() {
            return None;
        }
        created.extend(made);
    }
    for token in created {
        if game.obj(token).zone == Zone::Battlefield {
            let zcc = game.obj(token).zcc;
            // Sentinel goader seat never matches an active player, keeping the token goaded for the rest of the game.
            game.goaded.push((token, zcc, usize::MAX));
        }
    }
    Some(())
}
