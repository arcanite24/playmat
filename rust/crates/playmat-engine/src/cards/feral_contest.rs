//! Feral Contest: "Put a +1/+1 counter on target creature you control. Another target creature blocks it this turn
//! if able."

use super::*;
use crate::state::{Requirement, RequirementKind};

pub const HANDLERS: &[Handler] = &[Handler::effect("FeralContest.FeralContestEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (Some(attacker), Some(blocker)) = (cx.obj(0), cx.obj(1)) else {
        return Some(());
    };
    if game.obj(attacker).zone != Zone::Battlefield || game.obj(blocker).zone != Zone::Battlefield {
        return Some(());
    }
    let att_zcc = game.obj(attacker).zcc;
    let blk_zcc = game.obj(blocker).zcc;
    game.requirements.push(Requirement {
        kind: RequirementKind::MustBlock,
        obj: (blocker, blk_zcc),
        attacker: Some((attacker, att_zcc)),
        end_of_combat: false,
    });
    Some(())
}
