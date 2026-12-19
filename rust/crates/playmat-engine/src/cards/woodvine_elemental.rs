//! Woodvine Elemental: "Trample. Parley - Whenever Woodvine Elemental attacks, each player reveals the top card of
//! their library. For each nonland card revealed this way, attacking creatures you control get +1/+1 until end of
//! turn. Then each player draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WoodvineElemental.WoodvineElementalEffect", apply)];

/// Reveals the top card of each living player's library, counts nonland cards revealed, and boosts attacking
/// creatures controlled by the controller by +X/+X until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let mut revealed = Vec::new();
    let mut nonland_count = 0i32;
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(card) = game.player(p).library.first().copied() {
            revealed.push((card, Zone::Library));
            if !game.has_type(card, CardType::Land) {
                nonland_count += 1;
            }
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: revealed });
    }
    if nonland_count > 0 {
        let attackers: Vec<ObjId> = game
            .combat_groups
            .iter()
            .filter(|g| g.left.is_none())
            .map(|g| g.attacker)
            .filter(|&c| {
                game.obj(c).zone == Zone::Battlefield
                    && !game.obj(c).phased_out
                    && game.obj(c).controller == you
                    && game.has_type(c, CardType::Creature)
            })
            .collect();
        for c in attackers {
            boost(game, c, nonland_count, nonland_count, Duration::EndOfTurn);
        }
    }
    Some(())
}
