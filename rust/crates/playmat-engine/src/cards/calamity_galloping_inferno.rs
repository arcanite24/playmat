//! Calamity, Galloping Inferno: "Whenever Calamity, Galloping Inferno attacks while saddled, choose a nonlegendary
//! creature that saddled it this turn and create a tapped and attacking token that's a copy of it. Sacrifice that
//! token at the beginning of the next end step. Repeat this process once."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CalamityGallopingInferno.CalamityGallopingInfernoEffect", apply)
    .effects(&["new CreateTokenCopyTargetEffect(null, null, false, 1, true, true)"])];

fn saddlers(game: &Game, mount: ObjId, zcc: u32) -> Vec<ObjId> {
    let mark = format!("saddled mount {} {} {}", mount.0, zcc, game.turn);
    game.battlefield
        .iter()
        .copied()
        .filter(|o| {
            game.has_type(*o, CardType::Creature)
                && !game.has_supertype(*o, "LEGENDARY")
                && game.obj(*o).marks.contains(&mark)
        })
        .collect()
}

/// Twice, choose a nonlegendary creature that saddled this mount this turn (not targeted, from the saddle cost's
/// marks), create a tapped and attacking token copy of it, and sacrifice that token at the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (mount, zcc) = cx.source;
    if cx.effects.is_empty() || saddlers(game, mount, zcc).is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    for _ in 0..2 {
        let choices = saddlers(game, mount, zcc);
        if choices.is_empty() {
            continue;
        }
        let Some(&target) = choose_cards(game, d, you, &choices, &choices, 1, 1, &rule)?.first() else {
            continue;
        };
        let first = game.objs.len();
        cx.run_on(game, d, &cx.effects[..1], vec![Target::Obj(target)]);
        if d.stopped() {
            return None;
        }
        let made: Vec<ObjId> = (first..game.objs.len())
            .map(|i| ObjId(i as u32))
            .filter(|o| game.obj(*o).token && game.obj(*o).zone == Zone::Battlefield)
            .collect();
        remove_tokens_at_next_end_step(game, &made, mount, you, false);
    }
    Some(())
}
