//! Cemetery Illuminator: "Whenever Cemetery Illuminator enters or attacks, exile a card from a graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CemeteryIlluminator.CemeteryIlluminatorExileEffect", apply)];

/// Choose a card from any graveyard (not targeted) and exile it into this permanent's exile zone
/// (`CardUtil.getExileZoneId(game, source.getSourceId(), source.getStackMomentSourceZCC())`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can: Vec<ObjId> = (0..game.seats()).flat_map(|p| game.player(p).graveyard.clone()).collect();
    if can.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&card) = choose_cards(game, d, you, &can, &can, 1, 1, &rule)?.first() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some(cx.source);
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}
