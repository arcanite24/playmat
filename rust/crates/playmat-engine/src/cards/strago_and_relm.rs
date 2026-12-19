//! Strago and Relm: "Sketch and Lore - {2}{R}, {T}: Target opponent exiles cards from the top of their library until
//! they exile an instant, sorcery, or creature card. You may cast that card without paying its mana cost. If you cast a
//! creature spell this way, it gains haste and 'At the beginning of the end step, sacrifice this creature.' Activate
//! only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StragoAndRelm.StragoAndRelmEffect", apply)];

/// Exiles cards from the top of target opponent's library until an instant, sorcery, or creature card is exiled.
/// Optionally casts it without paying its mana cost; if a creature spell is cast this way, grants it haste and an
/// end-step sacrifice trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    if game.player(opp).lost {
        return Some(());
    }
    let mut hit = None;
    let library = game.player(opp).library.clone();
    for card in library {
        game.move_to(card, Zone::Exile);
        if game.has_type(card, CardType::Instant)
            || game.has_type(card, CardType::Sorcery)
            || game.has_type(card, CardType::Creature)
        {
            hit = Some(card);
            break;
        }
    }
    let Some(card) = hit else { return Some(()) };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    let cast = cast_free(game, d, you, card);
    if d.stopped() {
        return None;
    }
    if cast && game.obj(card).zone == Zone::Stack && game.has_type(card, CardType::Creature) {
        let old = game.obj(card).def.clone();
        let o = game.obj_mut(card);
        if o.printed_def.is_none() {
            o.printed_def = Some(old);
        }
        let def = Arc::make_mut(&mut o.def);
        def.abilities.push(AbilityDef::HasteAbility);
        def.abilities.push(AbilityDef::TriggeredAbility {
            on: Trigger::StepBegins {
                step: "end".into(),
                who: "you".into(),
                graveyard: false,
                suspended: false,
                command: false,
            },
            effects: vec![EffectDef::SacrificeSourceEffect],
            targets: Vec::new(),
            optional: false,
            condition: None,
            trigger_condition: None,
            set_target_pointer: false,
            set_target_pointer_player: false,
            limit_per_turn: None,
            once_each_turn: false,
            modes: Vec::new(),
            mode_count: None,
            that_player_controls: false,
            that_player_name: None,
            that_player_owned: false,
            check: None,
            rule: "At the beginning of your end step, sacrifice {this}.".into(),
        });
    }
    Some(())
}
