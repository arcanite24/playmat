//! Sigarda's Vanguard: "Whenever Sigarda's Vanguard enters the battlefield or attacks, choose any
//! number of creatures with different powers. Those creatures gain double strike until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SigardasVanguard.SigardasVanguardEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| !game.obj(*o).phased_out && game.has_type(*o, CardType::Creature))
        .collect();
    // Java calls `player.choose(outcome, target, source, game)` with `TargetCreaturesWithDifferentPowers`
    // and `target.withNotTarget(true)`. Because `isNotTarget()` is true, `keepValidPossibleTargets` does
    // not invoke `canTarget`, and `HumanPlayer.choose` calls `target.add` directly without checking powers.
    // It also prompts once even when no creatures are available because `required` is false (min = 0).
    let mut chosen: Vec<ObjId> = Vec::new();
    loop {
        let left: Vec<ObjId> = creatures.iter().copied().filter(|c| !chosen.contains(c)).collect();
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let q = Query::Target { players: Vec::new(), objs: left.clone(), required: false };
        let ans = ask(game, d, you, &q);
        game.target_progress = prev_progress;
        match ans {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if left.contains(&o) => {
                chosen.push(o);
                if creatures.iter().all(|c| chosen.contains(c)) {
                    break;
                }
            }
            Answer::Stop => return None,
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => continue,
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    for c in chosen {
        grant(game, c, &AbilityDef::DoubleStrikeAbility);
    }
    Some(())
}
