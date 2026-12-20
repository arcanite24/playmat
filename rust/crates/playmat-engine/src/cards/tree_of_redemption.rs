//! Tree of Redemption: "Defender. {T}: Exchange your life total with Tree of Redemption's toughness."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("TreeOfRedemption.TreeOfRedemptionEffect", apply)];

/// Does nothing unless Tree of Redemption is still a creature on the battlefield and the values differ (or when you
/// can't gain life if your life total would increase); sets your life total to its toughness as a gain or loss, then
/// sets its base toughness to your previous life total for as long as it remains on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let me = cx.source_id();
    if !cx.source_on_battlefield(game) || !game.has_type(me, CardType::Creature) {
        return Some(());
    }
    let amount = game.power_toughness(me).1;
    let life = game.player(you).life;
    if life == amount || (life < amount && game.player(you).cant_gain_life) {
        return Some(());
    }
    if amount > life {
        gain_life(game, you, amount - life);
    } else {
        lose_life(game, you, life - amount);
    }
    let at = game.timestamp();
    let b = crate::state::BasePtSet {
        id: me,
        zcc: cx.source.1,
        power: None,
        toughness: Some(Amount::Fixed(life)),
        source: me,
        controller: you,
        x: cx.item.x,
        at,
        until_eot: false,
    };
    game.base_pt_sets.push(b);
    Some(())
}
