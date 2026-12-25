//! Crashing Wave: "Tap up to X target creatures, then distribute three stun counters among tapped creatures your
//! opponents control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrashingWave.CrashingWaveEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for _ in 0..3 {
        let cands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                o.controller != you && o.tapped && game.has_type(id, CardType::Creature)
            })
            .collect();
        if cands.is_empty() {
            break;
        }
        let Some(&perm) =
            choose_cards(game, d, you, &cands, &cands, 1, 1, "tapped creature an opponent controls")?.first()
        else {
            break;
        };
        if game.obj(perm).zone == Zone::Battlefield {
            add_counters_by(game, perm, "stun", 1, Some(you));
        }
    }
    Some(())
}
