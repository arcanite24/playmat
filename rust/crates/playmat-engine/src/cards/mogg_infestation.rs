//! Mogg Infestation: "Destroy all creatures target player controls. For each creature that died this way, create two
//! 1/1 red Goblin creature tokens under that player's control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MoggInfestation.MoggInfestationEffect", apply).tokens(&["GoblinToken"])];

/// Destroys all creatures target player controls, then creates two Goblin tokens under that player's control for each
/// creature that died this way (counting tokens that left the battlefield and cards still in a graveyard).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let creatures: Vec<(ObjId, bool)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out && game.obj(o).controller == target && game.has_type(o, CardType::Creature)
        })
        .map(|o| (o, game.obj(o).token))
        .collect();
    let mut died: Vec<(ObjId, bool)> = Vec::new();
    for (p, was_token) in creatures {
        destroy_with(game, p, true);
        let zone = game.obj(p).zone;
        if zone == Zone::Graveyard || (was_token && zone != Zone::Battlefield) {
            died.push((p, was_token));
        }
    }
    let count = died
        .into_iter()
        .filter(|&(p, was_token)| {
            let zone = game.obj(p).zone;
            zone == Zone::Graveyard || (was_token && zone != Zone::Battlefield)
        })
        .count();
    if count == 0 {
        return Some(());
    }
    let def = Arc::new(cx.tokens[0].card());
    token_image(game, &cx.tokens[0], cx.source_id());
    let total = count * 2 * token_copies(game, target, &def);
    for _ in 0..total {
        let token_def = made_token(game, target, def.clone());
        let id = game.create_obj(token_def, target, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, target, false);
    }
    Some(())
}
