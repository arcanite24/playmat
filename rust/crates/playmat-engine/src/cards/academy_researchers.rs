//! Academy Researchers: "When Academy Researchers enters, you may put an Aura card from your hand onto the
//! battlefield attached to Academy Researchers."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AcademyResearchers.AcademyResearchersEffect", apply)];

/// Aura cards in your hand that can enchant this permanent (`AuraCardCanAttachToPermanentId`), chosen with
/// `TargetCardInHand(0, 1, ...)`; the chosen card enters attached to this permanent while it is still there.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let me = cx.source_id();
    let cards: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|c| game.has_subtype(*c, "Aura") && can_attach(game, you, *c, me))
        .collect();
    let rule = item_rule(game, cx.item);
    let Some(&card) = choose_cards(game, d, you, &cards, &cards, 0, 1, &rule)?.first() else {
        return Some(());
    };
    game.attach_entering = Some((card, me, game.obj(me).zcc));
    put_onto_battlefield(game, d, card, you);
    game.attach_entering = None;
    (!d.stopped()).then_some(())
}

/// An enchantment card whose spell's target filter matches the permanent.
fn can_attach(game: &Game, you: Seat, card: ObjId, to: ObjId) -> bool {
    if !game.obj(card).is(CardType::Enchantment) {
        return false;
    }
    game.obj(card).def.spell.targets.iter().any(|t| match t {
        TargetDef::TargetPermanent { filter, .. } => game.filter_matches(filter, you, Some(card), to),
        t => possible_targets(game, you, t, Some(card)).1.contains(&to),
    })
}
