//! Spore Cloud: "Tap all blocking creatures. Prevent all combat damage that would be dealt this
//! turn. Each attacking creature and each blocking creature doesn't untap during its controller's
//! next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SporeCloud.SporeCloudEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let in_combat: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            game.has_type(*o, CardType::Creature)
                && (game.obj(*o).attacking.is_some() || !game.obj(*o).blocking.is_empty())
        })
        .collect();
    for o in in_combat {
        let zcc = game.obj(o).zcc;
        if !game.skip_next_untap.contains(&(o, zcc)) {
            game.skip_next_untap.push((o, zcc));
        }
    }
    Some(())
}
