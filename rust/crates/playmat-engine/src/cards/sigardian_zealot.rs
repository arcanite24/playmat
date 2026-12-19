//! Sigardian Zealot: "At the beginning of combat on your turn, choose any number of creatures with different powers.
//! Each of them gets +X/+X and gains vigilance until end of turn, where X is Sigardian Zealot's power."

use super::*;
use crate::state::{Boost, Grant};

pub const HANDLERS: &[Handler] = &[Handler::effect("SigardianZealot.SigardianZealotEffect", apply)];

/// Has the controller choose any number of creatures on the battlefield with distinct powers, then gives each +X/+X
/// and vigilance until end of turn, where X is Sigardian Zealot's power (using LKI if it left the battlefield).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let power = game.power_toughness(cx.source_id()).0;
    if power == 0 {
        return Some(());
    }
    let all_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature))
        .collect();
    if all_creatures.is_empty() {
        return Some(());
    }
    let mut chosen: Vec<ObjId> = Vec::new();
    loop {
        let used_powers: Vec<i32> = chosen.iter().map(|&c| game.power_toughness(c).0).collect();
        let left: Vec<ObjId> = all_creatures
            .iter()
            .copied()
            .filter(|&c| !chosen.contains(&c) && !used_powers.contains(&game.power_toughness(c).0))
            .collect();
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: false });
        game.target_progress = prev_progress;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|&c| c != o),
            Answer::Obj(o) if left.contains(&o) => {
                chosen.push(o);
                let used_powers: Vec<i32> = chosen.iter().map(|&c| game.power_toughness(c).0).collect();
                let any_left = all_creatures
                    .iter()
                    .copied()
                    .any(|c| !chosen.contains(&c) && !used_powers.contains(&game.power_toughness(c).0));
                if !any_left {
                    break;
                }
            }
            Answer::Stop => return None,
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    for c in chosen {
        let zcc = game.obj(c).zcc;
        Arc::make_mut(&mut game.boosts).push(Boost {
            target: c,
            zcc,
            power,
            toughness: power,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: false,
            switch: false,
        });
        Arc::make_mut(&mut game.grants).push(Grant {
            target: c,
            zcc,
            ability: AbilityDef::VigilanceAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
