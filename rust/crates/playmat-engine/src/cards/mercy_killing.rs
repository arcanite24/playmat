//! Mercy Killing: "Target creature's controller sacrifices it, then creates X 1/1 green and white Elf Warrior creature
//! tokens, where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MercyKilling.MercyKillingTokenEffect", apply).tokens(&["GreenWhiteElfWarriorToken"])];

/// Creates X 1/1 green and white Elf Warrior tokens under the sacrificed creature's controller's control, where X is
/// that creature's last known power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let Some(target) = cx.obj(0) else { return Some(()) };
    let o = game.obj(target);
    let power = o.power_lki.unwrap_or_else(|| game.power_toughness(target).0);
    let controller = o.controller;
    if power > 0 {
        let mut temp = cx.item.clone();
        temp.controller = controller;
        let e = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: crate::card::Amount::Fixed(power),
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        apply_each_effect(game, d, &temp, &[e], cx.legal, cx.source);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
