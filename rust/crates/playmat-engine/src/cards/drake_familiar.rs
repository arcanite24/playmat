//! Drake Familiar: "When Drake Familiar enters the battlefield, sacrifice it unless you return an enchantment to its
//! owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DrakeFamiliar.DrakeFamiliarEffect", apply)];

/// Lets the controller return an enchantment permanent to its owner's hand; otherwise sacrifices Drake Familiar.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|o| game.has_type(*o, CardType::Enchantment)).collect();
    if !possible.is_empty() && choose_use(game, d, you, "Return an enchantment to its owner's hand?")? {
        let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "enchantment")?;
        if let Some(&perm) = chosen.first() {
            if game.obj(perm).zone == Zone::Battlefield {
                game.move_to(perm, Zone::Hand);
                return Some(());
            }
        }
    }
    if cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
