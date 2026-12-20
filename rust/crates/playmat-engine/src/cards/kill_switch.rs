//! Kill Switch: "{2}, {T}: Tap all other artifacts. They don't untap during their controllers' untap steps for as
//! long as Kill Switch remains tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KillSwitch.KillSwitchEffect", apply)];

/// Taps all other artifacts and keeps them from untapping during their controllers' untap steps while Kill Switch
/// remains tapped on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, szcc) = cx.source;
    let source_here = cx.source_on_battlefield(game);
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Artifact) && (!source_here || o != src))
        .collect();
    if source_here {
        for &o in &artifacts {
            let zcc = game.obj(o).zcc;
            game.dont_untap_while.push((o, zcc, src, szcc, None));
        }
    }
    for o in artifacts {
        if game.obj(o).zone == Zone::Battlefield {
            tap(game, o);
        }
    }
    Some(())
}
