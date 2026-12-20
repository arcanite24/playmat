//! Auriok Survivors: "When Auriok Survivors enters, you may return target Equipment card from your graveyard to the
//! battlefield. If you do, you may attach it to Auriok Survivors."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AuriokSurvivors.AuriokSurvivorsEffect", apply)];

/// If the returned Equipment and the source permanent are both on the battlefield, you may attach it to the source.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else { return Some(()) };
    if game.obj(p).zone != Zone::Battlefield || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let source = cx.source_id();
    let message = format!("Attach {} to {}?", game.obj(p).name(), game.obj(source).name());
    if choose_use(game, d, you, &message)?
        && game.obj(p).zone == Zone::Battlefield
        && cx.source_on_battlefield(game)
        && p != source
        && game.attached(p) != Some(source)
        && !game.has_type(p, CardType::Creature)
        && !game.protected_from(source, p)
    {
        let zcc = game.obj(source).zcc;
        game.attach_to(p, source, zcc);
    }
    Some(())
}
