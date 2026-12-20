//! Kadena's Silencer: "When Kadena's Silencer is turned face up, counter all abilities your opponents control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KadenasSilencer.KadenasSilencerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    Arc::make_mut(&mut game.stack).retain(|item| {
        let is_ability = item.ability.is_some() || item.delayed.is_some();
        !(is_ability && item.controller != you)
    });
    Some(())
}
