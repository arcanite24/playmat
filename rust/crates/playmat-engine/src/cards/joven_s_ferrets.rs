//! Joven's Ferrets: "At end of combat, tap all creatures that blocked Joven's Ferrets this turn. They don't untap
//! during their controller's next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JovensFerrets.JovensFerretsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let src_zcc = if game.obj(src).zone == Zone::Battlefield {
        game.obj(src).zcc
    } else if let Some(l) = game.watch.left_battlefield.iter().rev().find(|l| l.id == src) {
        l.zcc
    } else {
        cx.source.1
    };
    let to_tap: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| {
            c != src
                && game.has_type(c, CardType::Creature)
                && game
                    .watch
                    .blocks
                    .iter()
                    .any(|(blocker, att)| blocker.0 == c && blocker.1 == game.obj(c).zcc && *att == (src, src_zcc))
        })
        .collect();
    for creature in to_tap {
        tap(game, creature);
        cx.run_on(
            game,
            d,
            &[EffectDef::DontUntapInControllersNextUntapStepTargetEffect],
            vec![Target::Obj(creature)],
        );
    }
    Some(())
}
