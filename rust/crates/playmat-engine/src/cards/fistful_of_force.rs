//! Fistful of Force: "Target creature gets +2/+2 until end of turn. Clash with an opponent. If you win, that creature
//! gets an additional +2/+2 and gains trample until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FistfulOfForce.FistfulOfForceEffect", apply)];

/// Gives target creature +2/+2 until end of turn, then clashes; if the controller wins, gives it another +2/+2 and
/// trample until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(c) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(c).zone != Zone::Battlefield {
        return Some(());
    }
    boost(game, c, 2, 2, Duration::EndOfTurn);
    let (won, _) = do_clash(game, d, cx.controller(), cx.source)?;
    if won {
        boost(game, c, 2, 2, Duration::EndOfTurn);
        grant(game, c, &AbilityDef::TrampleAbility);
    }
    Some(())
}
