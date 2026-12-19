//! Slaughter the Strong: "Each player chooses any number of creatures they control with total power 4 or less,
//! then sacrifices all other creatures they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SlaughterTheStrong.SlaughterTheStrongEffect", apply)];

/// Each player in turn order starting with the controller toggles creatures they control whose total power stays
/// 4 or less (`power < 5 - power_sum`), then sacrifices all other creatures they control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    for p in (0..n).map(|i| (you + i) % n) {
        if game.player(p).lost {
            continue;
        }
        let mut selected: Vec<ObjId> = Vec::new();
        loop {
            let power_sum: i32 = selected
                .iter()
                .filter(|id| game.obj(**id).zone == Zone::Battlefield)
                .map(|id| game.power_toughness(*id).0)
                .sum();
            let can: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|id| {
                    game.obj(*id).controller == p
                        && game.has_type(*id, CardType::Creature)
                        && (selected.contains(id) || game.power_toughness(*id).0 < 5 - power_sum)
                })
                .collect();
            if !can.is_empty() {
                match ask(game, d, p, &Query::Cards { objs: can.clone(), required: false }) {
                    Answer::Obj(o) if selected.contains(&o) => {
                        selected.retain(|c| *c != o);
                        continue;
                    }
                    Answer::Obj(o) if can.contains(&o) => {
                        selected.push(o);
                        continue;
                    }
                    Answer::Stop => return None,
                    Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => continue,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            }
            // Java's `SlaughterTheStrongEffect`: for a human player, when no creature is picked (or none match),
            // confirm via "Creature selection" before ending the loop.
            if choose_use(game, d, p, "Creature selection")? {
                break;
            }
        }
        let doomed: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| {
                game.obj(*id).controller == p
                    && game.has_type(*id, CardType::Creature)
                    && !selected.contains(id)
            })
            .collect();
        for o in doomed {
            sacrifice(game, o);
        }
    }
    Some(())
}
