//! Vulshok Factory: "{T}: Add {R}. Put a charge counter on Vulshok Factory. {2}{R}, {T}, Sacrifice Vulshok Factory:
//! Create an X/X colorless Golem artifact creature token with haste, where X is the number of charge counters on
//! Vulshok Factory. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("VulshokFactory.VulshokFactoryEffect", apply).tokens(&["HasteGolemToken"])];

/// Creates an X/X colorless Golem artifact creature token with haste, using the source's last known charge counters.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let x = if game.obj(src).zone == Zone::Battlefield {
        game.obj(src).counter("charge")
    } else {
        game.obj(src).lki_counters.iter().find(|(n, _)| n == "charge").map_or(0, |(_, k)| *k)
    };
    let e = EffectDef::CreateXXTokenEffect { token: cx.tokens[0].clone(), amount: Amount::Fixed(x) };
    cx.run_on(game, d, &[e], Vec::new());
    (!d.stopped()).then_some(())
}
