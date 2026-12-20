//! Disruption Aura: "Enchant artifact. Enchanted artifact has 'At the beginning of your upkeep, sacrifice this
//! artifact unless you pay its mana cost.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DisruptionAura.DisruptionAuraEffect", apply)];

/// The artifact's controller may pay its mana cost; otherwise they sacrifice it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifact = cx.source_id();
    let cost = game.obj(artifact).def.cost.clone();
    let message = format!("Pay {} mana cost ?", game.obj(artifact).name());
    if choose_use(game, d, you, &message)? {
        let paid = pay_mana(game, d, you, &cost);
        if d.stopped() {
            return None;
        }
        if paid {
            return Some(());
        }
    }
    if cx.source_on_battlefield(game) {
        sacrifice(game, artifact);
    }
    Some(())
}
