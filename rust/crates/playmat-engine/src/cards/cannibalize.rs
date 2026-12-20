//! Cannibalize: "Choose two target creatures controlled by the same player. Exile one of the creatures and put two
//! +1/+1 counters on the other."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Cannibalize.CannibalizeEffect", apply)];

/// Exiles one of the targeted creatures and puts two +1/+1 counters on the other.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let perms: Vec<ObjId> =
        cx.objs(0).into_iter().filter(|&p| game.obj(p).zone == Zone::Battlefield).collect();
    match perms.as_slice() {
        [] => {}
        [p] => {
            let name = game.obj(*p).def.name.clone();
            let msg = format!("Exile {name} or put two +1/+1 counters on it? (Yes: Exile, No: Add counters)");
            if choose_use(game, d, controller, &msg)? {
                game.move_to(*p, Zone::Exile);
            } else {
                add_counters_by(game, *p, "+1/+1", 2, Some(controller));
            }
        }
        [p1, p2, ..] => {
            let n1 = game.obj(*p1).def.name.clone();
            let n2 = game.obj(*p2).def.name.clone();
            let msg = format!(
                "Exile {n1} or {n2}? (Yes: Exile {n1}, No: Exile {n2}; the other gets two +1/+1 counters)"
            );
            if choose_use(game, d, controller, &msg)? {
                game.move_to(*p1, Zone::Exile);
                if game.obj(*p2).zone == Zone::Battlefield {
                    add_counters_by(game, *p2, "+1/+1", 2, Some(controller));
                }
            } else {
                game.move_to(*p2, Zone::Exile);
                if game.obj(*p1).zone == Zone::Battlefield {
                    add_counters_by(game, *p1, "+1/+1", 2, Some(controller));
                }
            }
        }
    }
    Some(())
}
