//! Karn's Sylex: "Karn's Sylex enters tapped.
//! Players can't pay life to cast spells or to activate abilities that aren't mana abilities.
//! {X}, {T}, Exile Karn's Sylex: Destroy each nonland permanent with mana value X or less. Activate only as a
//! sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KarnsSylex.KarnsSylexDestroyEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && !game.has_type(id, CardType::Land)
                && game.obj(id).def.mana_value() as i32 <= x
        })
        .collect();
    for id in targets {
        destroy(game, id);
    }
    Some(())
}
