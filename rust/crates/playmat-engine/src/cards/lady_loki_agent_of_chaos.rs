//! Lady Loki, Agent of Chaos: "Whenever you cast your first instant, sorcery, or Villain spell each turn, exile
//! it, then exile cards from the top of your library until you exile a nonland card. Lady Loki deals damage to each
//! opponent equal to the difference between that spell's mana value and that nonland card's mana value. You may cast
//! that card without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "LadyLokiAgentOfChaos.LadyLokiAgentOfChaosTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new LadyLokiAgentOfChaosEffect(), filter, false, SetTargetPointer.SPELL)",
        is_first_matching,
    ),
    Handler::effect("LadyLokiAgentOfChaos.LadyLokiAgentOfChaosEffect", apply),
];

fn matches_spell(game: &Game, id: ObjId) -> bool {
    let def = &game.obj(id).def;
    def.is(CardType::Instant)
        || def.is(CardType::Sorcery)
        || def.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Villain"))
}

fn is_first_matching(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|g| g.first()) else {
        return false;
    };
    let matching: Vec<ObjId> = game
        .watch
        .spells
        .iter()
        .filter(|s| s.caster == item.controller && matches_spell(game, s.card))
        .map(|s| s.card)
        .collect();
    matching.len() == 1 && matching[0] == *spell
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let spell_mv = game.obj(spell).def.mana_value() as i32;
    if game.obj(spell).zone == Zone::Stack {
        game.move_to(spell, Zone::Exile);
    }
    let mut found: Option<ObjId> = None;
    loop {
        let Some(&top) = game.player(you).library.first() else {
            break;
        };
        game.move_to(top, Zone::Exile);
        if game.obj(top).zone == Zone::Exile && !game.obj(top).def.is(CardType::Land) {
            found = Some(top);
            break;
        }
    }
    let Some(card) = found else { return Some(()) };
    let card_mv = game.obj(card).def.mana_value() as i32;
    let diff = (spell_mv - card_mv).abs();
    let opps = game.opponents_of(you);
    for opp in opps {
        deal_damage(game, cx.source_id(), Target::Player(opp), diff, false);
    }
    super::breaching_dragonstorm::cast_for_free(game, d, you, card, |_, _| true)?;
    Some(())
}
