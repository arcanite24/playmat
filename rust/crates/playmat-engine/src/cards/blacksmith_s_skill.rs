//! Blacksmith's Skill: "Target permanent gains hexproof and indestructible until end of turn. If it's an artifact
//! creature, it gets +2/+2 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlacksmithsSkill.BlacksmithsSkillEffect", apply)];

/// Gives the target permanent +2/+2 until end of turn if it is both an artifact and a creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else { return Some(()) };
    if game.obj(p).zone == Zone::Battlefield
        && game.has_type(p, CardType::Artifact)
        && game.has_type(p, CardType::Creature)
    {
        boost(game, p, 2, 2, Duration::EndOfTurn);
    }
    Some(())
}
