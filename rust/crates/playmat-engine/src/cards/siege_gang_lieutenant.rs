//! Siege-Gang Lieutenant: "Lieutenant - At the beginning of combat on your turn, if you control your commander,
//! create two 1/1 red Goblin creature tokens. Those tokens gain haste until end of turn. {2}, Sacrifice a Goblin:
//! Siege-Gang Lieutenant deals 1 damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SiegeGangLieutenant.SiegeGangLieutenantEffect", apply)
    .effects(&["new CreateTokenEffect(new GoblinToken(), 2)"])];

/// Creates two 1/1 red Goblin creature tokens and grants them haste until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before = game.objs.len();
    cx.run_on(game, d, &cx.effects[..1], Vec::new());
    if d.stopped() {
        return None;
    }
    let made: Vec<ObjId> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield)
        .collect();
    for t in made {
        grant(game, t, &AbilityDef::HasteAbility);
    }
    Some(())
}
