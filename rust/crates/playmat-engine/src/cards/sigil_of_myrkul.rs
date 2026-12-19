//! Sigil of Myrkul: "At the beginning of combat on your turn, mill a card. When you do, if there are four or more
//! creature cards in your graveyard, put a +1/+1 counter on target creature you control and it gains deathtouch until
//! end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SigilOfMyrkul.SigilOfMyrkulEffect", apply)
    .effects(&[
        "new AddCountersTargetEffect(CounterType.P1P1.createInstance())",
        "new GainAbilityTargetEffect(DeathtouchAbility.getInstance())",
    ])
    .filters(&["StaticFilters.FILTER_CONTROLLED_CREATURE"])];

/// Mills one card; if at least one card was milled, queues the reflexive trigger with its intervening-if check for
/// four or more creature cards in your graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top = game.player(you).library.first().copied();
    let Some(card) = top else { return Some(()) };
    note(game, EventKind::Milled, Some(you), None, None, 1);
    game.move_to(card, Zone::Graveyard);
    let Some(filter) = cx.filters.first().cloned() else { return Some(()) };
    let condition = crate::card::Condition::CardsInGraveyard {
        filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
        n: 4,
    };
    let target = TargetDef::TargetPermanent {
        filter,
        min: 1,
        max: 1,
        distribute: None,
        x_count: false,
        count: None,
    };
    let delayed = Delayed {
        rule: "If there are four or more creature cards in your graveyard, put a +1/+1 counter on target creature you control and it gains deathtouch until end of turn.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: cx.effects.to_vec(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: Some(condition),
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
