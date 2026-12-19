//! Deepwood Elder: "{X}{G}{G}, {T}, Discard a card: X target lands become Forests until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeepwoodElder.DeepwoodElderEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut changed = false;
    for target in cx.objs(0) {
        if game.obj(target).zone == Zone::Battlefield {
            let lz = game.obj(target).zcc;
            game.land_becomes.push(crate::state::LandBecomes {
                land: target,
                land_zcc: lz,
                source: None,
                until_eot: true,
                lose_other: true,
                land_types: vec!["Forest".into()],
            });
            changed = true;
        }
    }
    if changed {
        refresh_land_types(game);
    }
    Some(())
}
