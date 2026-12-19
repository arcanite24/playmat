//! Dismantle: "Destroy target artifact. If that artifact had counters on it, put that many +1/+1 counters or charge
//! counters on an artifact you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Dismantle.DismantleEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let counter_count: i32 = game.obj(perm).counters.iter().map(|(_, n)| (*n).max(0)).sum();
    destroy(game, perm);
    if counter_count > 0 {
        let artifacts: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| {
                let o = game.obj(*id);
                o.controller == controller && !o.phased_out && game.has_type(*id, CardType::Artifact)
            })
            .collect();
        if !artifacts.is_empty() {
            let chosen = pick_objects(game, d, controller, &artifacts, 1, 1)?;
            let use_p1p1 = ask_choice_bool(
                game,
                d,
                controller,
                "Choose which kind of counters to add".into(),
                "+1/+1 counters",
                "Charge counters",
            )?;
            let name = if use_p1p1 { "+1/+1" } else { "charge" };
            let Some(&artifact) = chosen.first() else { return Some(()) };
            if game.obj(artifact).zone == Zone::Battlefield {
                put_counters(game, artifact, name, counter_count, controller);
            }
        }
    }
    Some(())
}
