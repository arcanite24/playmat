//! Visions of Ruin: "Each opponent sacrifices an artifact. For each artifact sacrificed this way, you create a
//! Treasure token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("VisionsOfRuin.VisionsOfRuinEffect", apply).tokens(&["TreasureToken"])];

/// Each opponent chooses an artifact they control, then all chosen artifacts are sacrificed simultaneously. For each
/// artifact sacrificed this way, the controller creates a Treasure token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let opps: Vec<Seat> =
        (1..game.seats()).map(|i| (you + i) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    let mut to_sacrifice: Vec<ObjId> = Vec::new();
    for opp in opps {
        let artifacts: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                !o.phased_out && o.controller == opp && game.has_type(id, CardType::Artifact)
            })
            .collect();
        if artifacts.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, opp, &artifacts, &artifacts, 1, 1, &rule)?;
        if let Some(&perm) = chosen.first() {
            to_sacrifice.push(perm);
        }
    }
    let mut sacrificed = 0i32;
    for perm in to_sacrifice {
        if game.obj(perm).zone == Zone::Battlefield {
            let zcc = game.obj(perm).zcc;
            sacrifice(game, perm);
            if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != zcc {
                sacrificed += 1;
            }
        }
    }
    if sacrificed > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, sacrificed);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
