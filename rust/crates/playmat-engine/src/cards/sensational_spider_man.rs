//! Sensational Spider-Man: "Whenever Sensational Spider-Man attacks, tap target creature defending
//! player controls and put a stun counter on it. Then you may remove up to three stun counters from
//! among all permanents. Draw cards equal to the number of stun counters removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SensationalSpiderMan.SensationalSpiderManEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let perms: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|o| game.obj(*o).counter("stun") > 0).collect();
    if perms.is_empty() {
        return Some(());
    }
    let mut counts: Vec<(ObjId, i32)> = Vec::new();
    let mut total = 0i32;
    while total < 3 {
        let prev = game.target_progress.take();
        let chosen_objs: Vec<ObjId> = counts.iter().map(|(o, _)| *o).collect();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs,
            can_done: true,
        });
        let answer = ask(game, d, you, &Query::Cards { objs: perms.clone(), required: false });
        game.target_progress = prev;
        match answer {
            Answer::Obj(o) if perms.contains(&o) => {
                if let Some(entry) = counts.iter_mut().find(|(id, _)| *id == o) {
                    entry.1 += 1;
                } else {
                    counts.push((o, 1));
                }
                total += 1;
            }
            Answer::Stop => return None,
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    let mut removed = 0;
    for (p, amt) in counts {
        if amt <= 0 {
            continue;
        }
        let o = game.obj_mut(p);
        let mut take = amt;
        for (name, count) in o.counters.iter_mut() {
            if name == "stun" && take > 0 && *count > 0 {
                let d_n = (*count).min(take);
                *count -= d_n;
                take -= d_n;
                removed += d_n;
            }
        }
        o.counters.retain(|(_, c)| *c != 0);
    }
    if removed > 0 {
        draw(game, you, removed as usize);
    }
    Some(())
}
