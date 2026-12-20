//! Entrapment Maneuver: "Target player sacrifices an attacking creature. You create X 1/1 white Soldier creature
//! tokens, where X is that creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("EntrapmentManeuver.EntrapmentManeuverSacrificeEffect", apply).tokens(&["SoldierToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let attacking: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let o = game.obj(*id);
            o.controller == player
                && !o.phased_out
                && o.attacking.is_some()
                && game.has_type(*id, CardType::Creature)
        })
        .collect();
    if attacking.is_empty() {
        return Some(());
    }
    let chosen = pick_objects(game, d, player, &attacking, 1, 1)?;
    let Some(&perm) = chosen.first() else { return Some(()) };
    if game.obj(perm).zone == Zone::Battlefield {
        let (_, amount) = game.power_toughness(perm);
        sacrifice(game, perm);
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, amount);
        }
    }
    Some(())
}
