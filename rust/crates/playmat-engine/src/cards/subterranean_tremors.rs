//! Subterranean Tremors: "Subterranean Tremors deals X damage to each creature without flying. If X is 4 or more,
//! destroy all artifacts. If X is 8 or more, create an 8/8 red Lizard creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SubterraneanTremors.SubterraneanTremorsEffect", apply)
        .tokens(&["SubterraneanTremorsLizardToken"]),
];

/// Deals X damage to each creature without flying; destroys all artifacts if X >= 4; creates an 8/8 Lizard token if
/// X >= 8.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let src = cx.source_id();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && !game.has_ability(o, &AbilityDef::FlyingAbility))
        .collect();
    for c in creatures {
        if game.obj(c).zone == Zone::Battlefield {
            deal_damage(game, src, Target::Obj(c), x, false);
        }
    }
    if x >= 4 {
        let artifacts: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.has_type(o, CardType::Artifact))
            .collect();
        for a in artifacts {
            if game.obj(a).zone == Zone::Battlefield {
                destroy(game, a);
            }
        }
    }
    if x >= 8 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
