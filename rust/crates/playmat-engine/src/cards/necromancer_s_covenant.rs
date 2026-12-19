//! Necromancer's Covenant: "When Necromancer's Covenant enters the battlefield, exile all creature cards from
//! target player's graveyard, then create a 2/2 black Zombie creature token for each card exiled this way. Zombies
//! you control have lifelink."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "NecromancersCovenant.NecromancersConvenantEffect",
    apply,
)
.tokens(&["ZombieToken"])];

/// Exiles all creature cards from the targeted player's graveyard linked to this permanent, then creates that many
/// 2/2 black Zombie creature tokens under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let creatures: Vec<ObjId> = game
        .player(target)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    for c in creatures {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    let count = game.exile.iter().filter(|&&c| game.obj(c).exiled_with == Some((src, zcc))).count() as i32;
    if count > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
