//! Long List of the Ents: "I, II, III, IV, V, VI: Note a creature type that hasn't been noted for Long List of the
//! Ents. When you next cast a creature spell of that type this turn, that creature enters with an additional +1/+1
//! counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LongListOfTheEnts.LongListOfTheEntsEffect", apply)];

/// Notes a creature type not yet noted for this Saga and creates a delayed trigger that gives the next creature spell
/// of that type the controller casts this turn an additional +1/+1 counter as it enters.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let already: Vec<String> =
        game.obj(src).marks.iter().filter_map(|m| m.strip_prefix("ent_noted:").map(str::to_string)).collect();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(s) if !s.is_empty() && !already.iter().any(|old| old.eq_ignore_ascii_case(&s)) => break s,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    game.obj_mut(src).marks.push(format!("ent_noted:{chosen}"));
    if log::kept(game) {
        let line = format!("{} notes the creature type {}", log::player(you), chosen);
        log::inform(game, line);
    }
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::SpellCast {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Subtype { s: chosen }]),
            who: "you".into(),
            from_exile: false,
        },
        effects: vec![EffectDef::AddCounterNextSpellEffect { amount: 1 }],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: true,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "When you next cast a creature spell of that type this turn, that creature enters with an additional +1/+1 counter on it.".into(),
    };
    create_delayed_trigger(game, cx.item, &ability, &[], cx.source, true, false, true);
    Some(())
}
