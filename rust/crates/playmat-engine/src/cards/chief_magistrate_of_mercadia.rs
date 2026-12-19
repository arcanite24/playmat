//! Chief Magistrate of Mercadia: "At the beginning of your upkeep, create a 2/1 red Goblin creature token with
//! haste. Then if you're the monarch, for each creature token you control, create a token that's a copy of it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChiefMagistrateOfMercadia.ChiefMagistrateOfMercadiaEffect", apply)
        .effects(&["new CreateTokenCopyTargetEffect()"]),
];

/// Creates a token copy of each creature token the controller currently controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let tokens: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.token && o.controller == you && game.has_type(p, CardType::Creature)
        })
        .collect();
    for t in tokens {
        cx.run_on(game, d, cx.effects, vec![Target::Obj(t)]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
