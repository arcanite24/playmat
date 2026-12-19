//! Behemoth of Vault 0: "When Behemoth of Vault 0 dies, you may pay an amount of {E} equal to target nonland
//! permanent's mana value. When you do, destroy that permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BehemothOfVault0.BehemothOfVaultDoWhenCostPaid", apply)];

/// Offers to pay energy equal to the target nonland permanent's mana value; when paid, fires a reflexive trigger
/// destroying that permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let mv = game.obj(target).def.mana_value() as i32;
    if energy(game, you) < mv {
        return Some(());
    }
    let message = format!("Pay {mv} energy?");
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    add_energy(game, you, -mv);
    let delayed = Delayed {
        rule: "destroy that permanent.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DestroyTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(target, game.obj(target).zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
