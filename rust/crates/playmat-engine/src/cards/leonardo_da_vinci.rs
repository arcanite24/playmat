//! Leonardo da Vinci: "{2}{U}, {T}: Draw a card, then discard a card. If the discarded card was an artifact card,
//! exile it from your graveyard. If you do, create a token that's a copy of it, except it's a 0/2 Thopter artifact
//! creature with flying in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LeonardoDaVinci.LeonardoDaVinciEffect", apply)];

/// Draws a card and discards a card; if the discarded card is an artifact, exiles it from the graveyard and creates a
/// 0/2 Thopter artifact creature token copy with flying.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    let discarded = discard(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    let Some(&card) = discarded.first() else { return Some(()) };
    if !game.obj(card).is(CardType::Artifact) {
        return Some(());
    }
    let saved = game.obj(card).copiable();
    if game.obj(card).zone == Zone::Graveyard {
        game.move_to(card, Zone::Exile);
    }
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    token_copy_modified(game, d, card, you, 1, &|def: &mut CardDef| {
        *def = (*saved).clone();
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        if !def.types.contains(&CardType::Artifact) {
            def.types.push(CardType::Artifact);
        }
        if !def.subtypes.iter().any(|s| s == "Thopter") {
            def.subtypes.push("Thopter".into());
        }
        def.remove_pt_cda();
        def.power = 0;
        def.toughness = 2;
        def.abilities.push(AbilityDef::FlyingAbility);
    });
    (!d.stopped()).then_some(())
}
