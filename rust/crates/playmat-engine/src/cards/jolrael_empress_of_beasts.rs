//! Jolrael, Empress of Beasts: "{2}{G}, {T}, Discard two cards: All lands target player controls become 3/3 creatures
//! until end of turn. They're still lands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JolraelEmpressOfBeasts.JolraelEmpressOfBeastsEffect", apply)
    .effects(&[
        r#"new BecomesCreatureTargetEffect(new CreatureToken(3, 3), false, true, Duration.EndOfTurn)"#,
    ])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let lands: Vec<Target> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| game.obj(c).controller == target_player && game.has_type(c, CardType::Land))
        .map(Target::Obj)
        .collect();
    cx.run_on(game, d, &cx.effects[..1], lands);
    (!d.stopped()).then_some(())
}
