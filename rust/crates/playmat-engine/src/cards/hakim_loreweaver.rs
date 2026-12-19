//! Hakim, Loreweaver: "Flying. {U}{U}: Return target Aura card from your graveyard to the battlefield attached to
//! Hakim. Activate only during your upkeep and only if Hakim isn't enchanted. {U}{U}, {T}: Destroy all Auras attached
//! to Hakim."

use super::*;
use crate::card::{PutCards, TargetDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("HakimLoreweaver.HakimLoreweaverEffect", apply)];

/// Returns the targeted Aura card from your graveyard to the battlefield attached to Hakim if it can legally attach.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(aura) = cx.obj(0).filter(|&c| game.obj(c).zone == Zone::Graveyard) else {
        return Some(());
    };
    if game.protected_from(src, aura) {
        return Some(());
    }
    let can_attach = match game.obj(aura).def.spell.targets.first() {
        Some(TargetDef::TargetPermanent { filter, .. }) => game.filter_matches(filter, you, Some(aura), src),
        _ => false,
    };
    if !can_attach {
        return Some(());
    }
    game.attach_entering = Some((aura, src, src_zcc));
    let ok = put_cards(game, d, you, &[aura], PutCards::Battlefield);
    if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
        game.attach_entering = None;
    }
    if !ok {
        return None;
    }
    Some(())
}
