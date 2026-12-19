//! Mirror Golem: "Imprint - When Mirror Golem enters the battlefield, you may exile target card from a graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MirrorGolem.MirrorGolemImprintEffect", apply)];

/// Exiles the targeted card from a graveyard and, if Mirror Golem is still on the battlefield, links and imprints it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    let on_bf = cx.source_on_battlefield(game);
    game.move_to(card, Zone::Exile);
    if on_bf && game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}
