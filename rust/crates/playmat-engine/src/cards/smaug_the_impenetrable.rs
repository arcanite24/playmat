//! Smaug the Impenetrable: "Whenever Smaug is dealt noncombat damage, create that many Treasure tokens."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "SmaugTheImpenetrable.SmaugTheImpenetrableTriggeredAbility",
        "new DealtDamageToSourceTriggeredAbility(new SmaugCreateTreasures(), false)",
        has_noncombat_damage,
    ),
    Handler::effect("SmaugTheImpenetrable.SmaugCreateTreasures", create_treasures).tokens(&["TreasureToken"]),
];

fn noncombat_amount(game: &Game, item: &StackItem) -> i32 {
    let zcc = item.ability.map(|(_, z)| z).unwrap_or_else(|| game.obj(item.card).zcc);
    let mut sum = 0;
    for d in game.watch.damage.iter().rev() {
        if d.to == Target::Obj(item.card) && d.to_zcc == zcc {
            if !d.combat {
                sum += d.amount;
            }
        } else if sum > 0 {
            break;
        }
    }
    sum
}

fn has_noncombat_damage(game: &Game, item: &StackItem) -> bool {
    let same = |r: &StackItem| r.card == item.card && r.ability == item.ability;
    if game.checking_item.as_ref().is_some_and(same) || game.resolving_item.as_ref().is_some_and(same) {
        return true;
    }
    noncombat_amount(game, item) > 0
}

fn create_treasures(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = noncombat_amount(game, cx.item);
    if amount > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, amount);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
