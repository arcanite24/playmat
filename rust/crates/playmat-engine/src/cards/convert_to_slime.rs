//! Convert to Slime: "Destroy up to one target artifact, up to one target creature, and up to one target enchantment.
//! Delirium - Then if there are four or more card types among cards in your graveyard, create an X/X green Ooze
//! creature token, where X is the total mana value of permanents destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ConvertToSlime.ConvertToSlimeEffect", apply).tokens(&["OozeToken"])];

/// Destroys each legal target across the three target groups, totals the mana value of permanents actually destroyed,
/// and creates an X/X green Ooze token if delirium holds.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut total: i32 = 0;
    for i in 0..3 {
        if let Some(p) = cx.obj(i) {
            if game.obj(p).zone == Zone::Battlefield {
                let mv = game.obj(p).def.mana_value() as i32;
                let zcc = game.obj(p).zcc;
                destroy(game, p);
                if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                    total += mv;
                }
            }
        }
    }
    let types = game.value(
        &crate::card::Amount::Of(crate::card::Value::CardTypesInYourGraveyard),
        controller,
        cx.source_id(),
        0,
    );
    if types >= 4 {
        if let Some(base) = cx.tokens.first() {
            let mut token = base.clone();
            token.power = total;
            token.toughness = total;
            cx.create_tokens(game, d, &token, 1);
        }
    }
    Some(())
}
