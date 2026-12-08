//! Neyith of the Dire Hunt: "Whenever one or more creatures you control fight or become blocked, draw a card. At the
//! beginning of combat on your turn, you may pay {2}{R/G}. If you do, double target creature's power until end of turn.
//! That creature must be blocked this combat if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NeyithOfTheDireHunt.NeyithOfTheDireHuntEffect", apply)];

/// Doubles target creature's power until end of turn and requires it to be blocked this combat if able.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0) else { return Some(()) };
    if game.obj(o).zone != Zone::Battlefield {
        return Some(());
    }
    let p = game.power_toughness(o).0;
    boost(game, o, p, 0, crate::card::Duration::EndOfTurn);
    game.requirements.push(Requirement {
        kind: RequirementKind::MustBeBlockedByAtLeastOne,
        obj: (o, game.obj(o).zcc),
        attacker: None,
        end_of_combat: true,
    });
    Some(())
}
