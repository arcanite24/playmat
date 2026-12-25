//! Discreet Retreat: "Enchanted land has '{T}: Add two mana of any one color. Spend this mana only to cast outlaw
//! spells or activate abilities of outlaw sources.' Whenever you cast your first outlaw spell each turn, you draw a
//! card and you lose 1 life."

use super::*;

const OUTLAWS: [&str; 5] = ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"];

fn is_outlaw(game: &Game, id: ObjId) -> bool {
    game.obj(id).def.all_creature_types || OUTLAWS.iter().any(|s| game.has_subtype(id, s))
}

pub const HANDLERS: &[Handler] = &[
    Handler::spend("DiscreetRetreat.DiscreetRetreatManaBuilder", spend),
    Handler::trigger(
        "DiscreetRetreat.DiscreetRetreatTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new DrawCardSourceControllerEffect(1, true), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
        first_outlaw_spell,
    ),
];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    is_outlaw(game, cx.on)
}

fn first_outlaw_spell(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|v| v.first()) else {
        return false;
    };
    if !is_outlaw(game, *spell) {
        return false;
    }
    let you = item.controller;
    let outlaws_cast: Vec<ObjId> = game
        .watch
        .spells
        .iter()
        .filter(|s| s.caster == you && is_outlaw(game, s.card))
        .map(|s| s.card)
        .collect();
    outlaws_cast.len() == 1 && outlaws_cast[0] == *spell
}
