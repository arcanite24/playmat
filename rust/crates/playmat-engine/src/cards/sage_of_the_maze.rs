//! Sage of the Maze: "{T}: Add two mana in any combination of colors. {T}: Until end of turn, target land you
//! control becomes an X/X Citizen creature with haste in addition to its other types, where X is twice the number of
//! Gates you control. Activate only as a sorcery. Tap an untapped Gate you control: Untap Sage of the Maze."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SageOfTheMaze.SageOfTheMazeEffect", apply).effects(&[
    r#"new BecomesCreatureTargetEffect(new CreatureToken(0, 0, "").withSubType(SubType.CITIZEN).withAbility(HasteAbility.getInstance()), false, true, Duration.EndOfTurn)"#,
])];

/// Turns the targeted land into an X/X Citizen creature with haste in addition to its other types until end of turn,
/// where X is twice the number of Gates the controller controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let gates = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && game.has_subtype(o, "Gate"))
        .count() as i32;
    let pt = gates * 2;
    let Some(mut effect) = cx.effects.first().cloned() else { return Some(()) };
    if let EffectDef::BecomesCreatureTargetEffect { token, .. } = &mut effect {
        token.power = pt;
        token.toughness = pt;
    }
    cx.run_on(game, d, &[effect], vec![Target::Obj(target)]);
    (!d.stopped()).then_some(())
}
