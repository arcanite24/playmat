//! Crashing Boars: "Whenever Crashing Boars attacks, defending player chooses an untapped creature they control.
//! That creature blocks Crashing Boars this turn if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrashingBoars.CrashingBoarsEffect", apply)];

/// Defending player chooses an untapped creature they control; that creature must block this attacker this turn if
/// able.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(defending) = cx.player(0) else {
        return Some(());
    };
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let obj = game.obj(o);
            !obj.phased_out
                && obj.controller == defending
                && !obj.tapped
                && game.has_type(o, CardType::Creature)
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, defending, &possible, 1, 1)?;
    if let Some(&blocker) = chosen.first() {
        let zcc = game.obj(blocker).zcc;
        game.requirements.push(Requirement {
            kind: RequirementKind::MustBlock,
            obj: (blocker, zcc),
            attacker: Some(cx.source),
            end_of_combat: false,
        });
    }
    Some(())
}
