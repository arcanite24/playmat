//! Every question as a client callback: the engine's prompt (`playmat_engine::prompt`, compared with Java's) where it
//! renders one, and otherwise one the client can answer, with Java's shape and a plainer message.

use playmat_engine::card::CardDef;
use playmat_engine::decide::Query;
use playmat_engine::prompt::{object_html, prompt_view};
use playmat_engine::replay::reference;
use playmat_engine::state::{Game, ObjId, Seat, Zone};
use playmat_engine::view::cards_view;
use serde_json::{json, Map, Value};
use std::sync::{Arc, OnceLock};

fn all_creature_types() -> &'static [String] {
    static TYPES: OnceLock<Vec<String>> = OnceLock::new();
    TYPES.get_or_init(|| {
        let mut set = std::collections::BTreeSet::new();
        for card in playmat_engine::cards().iter() {
            for sub in &card.subtypes {
                if !playmat_engine::card::NON_CREATURE_TYPES.contains(&sub.as_str()) {
                    set.insert(sub.clone());
                }
            }
        }
        set.into_iter().collect()
    })
}

fn all_card_names() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut set = std::collections::BTreeSet::new();
        for card in playmat_engine::cards().iter() {
            set.insert(card.name.clone());
        }
        set.into_iter().collect()
    })
}

fn all_land_card_names() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut set = std::collections::BTreeSet::new();
        for card in playmat_engine::cards().iter() {
            if card.is(playmat_engine::card::CardType::Land) {
                set.insert(card.name.clone());
            }
        }
        set.into_iter().collect()
    })
}

fn all_nonland_card_names() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut set = std::collections::BTreeSet::new();
        for card in playmat_engine::cards().iter() {
            if !card.is(playmat_engine::card::CardType::Land) {
                set.insert(card.name.clone());
            }
        }
        set.into_iter().collect()
    })
}

fn message(method: &str, text: String, options: Value) -> Value {
    json!({"method": method, "data": {"message": text, "flag": false, "min": 0, "max": 0, "options": options}})
}

fn refs(game: &Game, ids: &[ObjId]) -> Vec<String> {
    ids.iter().map(|i| reference(game, *i)).collect()
}

/// What the question is about: the spell or ability being cast, put on the stack, or resolving
fn active_item(game: &Game) -> Option<&playmat_engine::state::StackItem> {
    game.unpaid
        .and_then(|at| game.stack.get(at))
        .or(game.resolving_item.as_ref())
        .or_else(|| game.targeting_trigger.then(|| game.stack.last()).flatten())
}

fn about(game: &Game) -> String {
    match active_item(game) {
        Some(item) => format!(" ({})", object_html(game, item.card)),
        None => String::new(),
    }
}

/// Whether a single-target player prompt is beneficial ("good") or harmful ("bad") to the target player,
/// mirroring Java's `HumanPlayer.markTargetOutcome`.
fn player_target_outcome(game: &Game) -> Option<&'static str> {
    use playmat_engine::card::EffectDef;
    let item = active_item(game)?;
    let def = game.item_def(item);
    let effects: &[EffectDef] = if let Some(d) = &item.delayed {
        &d.effects
    } else if let Some((k, _)) = item.ability {
        def.abilities.get(k).and_then(|a| a.triggered().map(|t| t.1).or_else(|| a.activated().map(|t| t.1)))?
    } else {
        let spell = &def.spell;
        if !item.modes.is_empty() && !spell.modes.is_empty() {
            let m = item.modes[0];
            spell.modes.get(m).map(|mode| mode.effects.as_slice()).unwrap_or(&spell.effects)
        } else {
            &spell.effects
        }
    };
    let mut good = false;
    let mut bad = false;
    for e in effects {
        match e {
            EffectDef::DamageTargetEffect { .. }
            | EffectDef::DamageMultiEffect
            | EffectDef::LoseLifeTargetEffect { .. }
            | EffectDef::DiscardTargetEffect { .. }
            | EffectDef::SacrificeEffect { .. }
            | EffectDef::MillCardsTargetEffect { .. } => bad = true,
            EffectDef::DrawCardTargetEffect { .. }
            | EffectDef::GainLifeTargetEffect { .. }
            | EffectDef::PreventDamageToTargetEffect { .. } => good = true,
            _ => {}
        }
    }
    match (good, bad) {
        (true, false) => Some("good"),
        (false, true) => Some("bad"),
        _ => None,
    }
}

/// What a target question picks, from what it can pick (the engine's targets carry no text of their own; Java's say
/// `target.getMessage`): "any target", "target creature", "target player", …
fn target_kind(game: &Game, players: &[Seat], objs: &[ObjId]) -> &'static str {
    use playmat_engine::card::CardType;
    let all = |f: &dyn Fn(ObjId) -> bool| !objs.is_empty() && objs.iter().all(|o| f(*o));
    let on_field = |o: ObjId| game.obj(o).zone == Zone::Battlefield;
    let creature = |o: ObjId| on_field(o) && game.has_type(o, CardType::Creature);
    if objs.is_empty() {
        return if players.is_empty() { "a target" } else { "target player" };
    }
    if !players.is_empty() {
        return if objs
            .iter()
            .all(|o| creature(*o) || game.has_type(*o, CardType::Planeswalker) || game.has_type(*o, CardType::Battle))
        {
            "any target"
        } else {
            "a target"
        };
    }
    if all(&creature) {
        "target creature"
    } else if all(&|o| on_field(o) && game.has_type(o, CardType::Land)) {
        "target land"
    } else if all(&|o| on_field(o) && game.has_type(o, CardType::Artifact)) {
        "target artifact"
    } else if all(&|o| on_field(o) && game.has_type(o, CardType::Enchantment)) {
        "target enchantment"
    } else if all(&|o| on_field(o) && game.has_type(o, CardType::Planeswalker)) {
        "target planeswalker"
    } else if all(&on_field) {
        "target permanent"
    } else if all(&|o| game.obj(o).zone == Zone::Stack) {
        "target spell"
    } else if all(&|o| game.obj(o).zone == Zone::Graveyard) {
        "target card in a graveyard"
    } else {
        "a target"
    }
}

/// "Choose a card name" (`ChooseACardNameEffect`): the engine asks with no choices, so the host lists the names
/// that fit (`cards`: every card the engine has, sorted by name), searchable as Java's `ChoiceImpl` with
/// `setSearchEnabled`. Java offers the whole repository, but a card the engine lacks can't be in the game.
pub fn offer_names(prompt: &mut Value, q: &Query, cards: &[Arc<CardDef>]) {
    let Query::Choice { message, choices } = q else { return };
    if !choices.is_empty() || cards.first().and_then(|c| c.fits_name_question(message)).is_none() {
        return;
    }
    let names: Vec<&str> =
        cards.iter().filter(|c| c.fits_name_question(message) == Some(true)).map(|c| c.name.as_str()).collect();
    let choice = &mut prompt["data"]["choice"];
    choice["choices"] = json!(names);
    choice["searchEnabled"] = json!(true);
}

/// `{method, data}` for a question, ids as references
pub fn prompt(game: &Game, seat: Seat, q: &Query) -> Value {
    if let Some(p) = prompt_view(game, seat, q) {
        return p;
    }
    match q {
        Query::Target { players, objs, required } => {
            let mut targets: Vec<String> = players.iter().map(|p| format!("P{p}")).collect();
            targets.extend(refs(game, objs));
            // cards that aren't on the battlefield or the stack are shown to choose from
            let off: Vec<ObjId> = objs
                .iter()
                .copied()
                .filter(|o| !matches!(game.obj(*o).zone, Zone::Battlefield | Zone::Stack))
                .collect();
            // whom an attacker attacks: Java's `TargetDefender`, which the client answers with the one opponent
            let kind = if game.asking_defender {
                "player, planeswalker, or battle to attack"
            } else {
                target_kind(game, players, objs)
            };
            let mut options = Map::new();
            options.insert("queryType".into(), json!("PICK_TARGET"));
            options.insert("possibleTargets".into(), json!(targets.clone()));
            // an optional ("you may") trigger's targets: its "may" is asked when it resolves (`HumanPlayer`)
            if game.targeting_optional_trigger {
                options.insert("optionalTrigger".into(), json!(true));
            }
            if game.targeting_single && objs.is_empty() && !players.is_empty() && !game.asking_defender {
                if let Some(outcome) = player_target_outcome(game) {
                    options.insert("targetOutcome".into(), json!(outcome));
                }
            }
            if let Some(tp) = &game.target_progress {
                let mut chosen: Vec<String> = tp.chosen_players.iter().map(|p| format!("P{p}")).collect();
                chosen.extend(refs(game, &tp.chosen_objs));
                if !chosen.is_empty() {
                    options.insert("chosenTargets".into(), json!(chosen));
                }
                if tp.can_done {
                    options.insert("UI.right.btn.text".into(), json!("Done"));
                }
            }
            json!({"method": "GAME_TARGET", "data": {
                "message": format!("Select {kind}{}", about(game)), "flag": required,
                "cardsView1": cards_view(game, &off), "targets": targets, "min": 0, "max": 0,
                "options": options}})
        }
        Query::Cards { objs, required } => {
            // `CrewCost` / `SaddleCost`: pick untapped creatures right on the battlefield, showing selected power as
            // Java's `CrewAbility` / `SaddleAbility` does (the client's `autoCrew` reads "(selected power X of N)")
            if let Some(crew) = &game.crewing {
                let extra = format!("(selected power {} of {})", crew.selected_power, crew.need);
                let extra = if crew.selected_power >= crew.need {
                    format!("<font color='#208020'>{extra}</font>")
                } else {
                    extra
                };
                let text = format!("Select another untapped creature you control {extra}{}", about(game));
                let targets = refs(game, objs);
                let mut options = Map::new();
                options.insert("queryType".into(), json!("PICK_TARGET"));
                options.insert("targetZone".into(), json!("BATTLEFIELD"));
                options.insert("possibleTargets".into(), json!(targets.clone()));
                options.insert("chosenTargets".into(), json!(refs(game, &crew.chosen)));
                if !crew.chosen.is_empty() {
                    let btn = if crew.selected_power >= crew.need { "Done" } else { "Cancel" };
                    options.insert("UI.right.btn.text".into(), json!(btn));
                }
                return json!({"method": "GAME_TARGET", "data": {
                    "message": text, "flag": required, "targets": targets, "min": 0, "max": 0,
                    "options": options}});
            }
            let text = if game.step == Some(playmat_engine::state::Step::Cleanup) {
                "Select a card to discard".to_string()
            } else {
                format!("Select a card{}", about(game))
            };
            // a library search shows the whole library; only the cards of the filter can be picked, and the ones
            // chosen so far can be picked again to take them back (`HumanPlayer.chooseTarget`'s options)
            if let Some((shown, chosen)) = &game.searching {
                let possible: Vec<ObjId> =
                    shown.iter().copied().filter(|c| objs.contains(c) || chosen.contains(c)).collect();
                let mut options = Map::new();
                options.insert("queryType".into(), json!("PICK_TARGET"));
                options.insert("chosenTargets".into(), json!(refs(game, chosen)));
                // always send `possibleTargets` (even when empty) so the client knows 0 cards match instead of
                // falling back to treating every card in the library as clickable (#489)
                options.insert("possibleTargets".into(), json!(refs(game, &possible)));
                if !*required {
                    options.insert("UI.right.btn.text".into(), json!("Done"));
                }
                return json!({"method": "GAME_TARGET", "data": {
                    "message": text, "flag": required, "cardsView1": cards_view(game, shown),
                    "targets": refs(game, &possible), "min": 0, "max": 0, "options": options}});
            }
            // Surveil, Scry, library-order, and graveyard-search prompts: explicit instructions + all shown cards
            // visible with chosen cards highlighted and toggleable (#581, #489)
            if let Some(cp) = &game.card_prompt {
                let shown: &[ObjId] = if cp.shown.is_empty() { objs } else { &cp.shown };
                let possible: Vec<ObjId> =
                    shown.iter().copied().filter(|c| objs.contains(c) || cp.chosen.contains(c)).collect();
                let mut options = Map::new();
                options.insert("queryType".into(), json!("PICK_TARGET"));
                options.insert("chosenTargets".into(), json!(refs(game, &cp.chosen)));
                options.insert("possibleTargets".into(), json!(refs(game, &possible)));
                if !*required {
                    options.insert("UI.right.btn.text".into(), json!("Done"));
                }
                return json!({"method": "GAME_TARGET", "data": {
                    "message": format!("{}{}", cp.message, about(game)), "flag": required,
                    "cardsView1": cards_view(game, shown), "targets": refs(game, &possible),
                    "min": 0, "max": 0, "options": options}});
            }
            // cards in the asker's own hand are picked in the hand, not shown in a chooser (`TargetCardInHand` goes
            // through `HumanPlayer.chooseTarget`: no cards, the target's zone)
            let hand = &game.player(seat).hand;
            if !objs.is_empty() && objs.iter().all(|o| hand.contains(o)) {
                let targets = refs(game, objs);
                let mut options = Map::new();
                options.insert("queryType".into(), json!("PICK_TARGET"));
                options.insert("targetZone".into(), json!("HAND"));
                options.insert("possibleTargets".into(), json!(targets.clone()));
                if let Some(tp) = &game.target_progress {
                    if !tp.chosen_objs.is_empty() {
                        options.insert("chosenTargets".into(), json!(refs(game, &tp.chosen_objs)));
                    }
                    if tp.can_done {
                        options.insert("UI.right.btn.text".into(), json!("Done"));
                    }
                }
                return json!({"method": "GAME_TARGET", "data": {
                    "message": text, "flag": required, "targets": targets, "min": 0, "max": 0,
                    "options": options}});
            }
            // permanents on the battlefield are picked on the battlefield, not in a modal chooser (`TargetPermanent`)
            if !objs.is_empty() && objs.iter().all(|o| game.obj(*o).zone == Zone::Battlefield) {
                let kind = if objs.iter().all(|o| game.has_type(*o, playmat_engine::card::CardType::Creature)) {
                    "a creature"
                } else {
                    "a permanent"
                };
                let targets = refs(game, objs);
                let mut options = Map::new();
                options.insert("queryType".into(), json!("PICK_TARGET"));
                options.insert("targetZone".into(), json!("BATTLEFIELD"));
                options.insert("possibleTargets".into(), json!(targets.clone()));
                if let Some(tp) = &game.target_progress {
                    if !tp.chosen_objs.is_empty() {
                        options.insert("chosenTargets".into(), json!(refs(game, &tp.chosen_objs)));
                    }
                    if tp.can_done {
                        options.insert("UI.right.btn.text".into(), json!("Done"));
                    }
                }
                return json!({"method": "GAME_TARGET", "data": {
                    "message": format!("Select {kind}{}", about(game)), "flag": required, "targets": targets,
                    "min": 0, "max": 0,
                    "options": options}});
            }
            let mut options = Map::new();
            options.insert("queryType".into(), json!("PICK_TARGET"));
            if let Some(tp) = &game.target_progress {
                if !tp.chosen_objs.is_empty() {
                    options.insert("chosenTargets".into(), json!(refs(game, &tp.chosen_objs)));
                }
                if tp.can_done {
                    options.insert("UI.right.btn.text".into(), json!("Done"));
                }
            }
            json!({"method": "GAME_TARGET", "data": {
                "message": text, "flag": required, "cardsView1": cards_view(game, objs),
                "targets": refs(game, objs), "min": 0, "max": 0, "options": options}})
        }
        Query::BlockTarget { attackers } => json!({"method": "GAME_TARGET", "data": {
            "message": "Select an attacker to block", "flag": true, "targets": refs(game, attackers),
            "min": 0, "max": 0, "options": {"queryType": "PICK_TARGET"}}}),
        Query::PickTrigger { triggers, .. } => {
            // each waiting trigger by its place in the list the engine asks about (`AbilityView`: the source's name)
            let mut cards = Map::new();
            for (i, (source, rule)) in triggers.iter().enumerate() {
                let r = format!("T{seat}.{i}");
                let name = game.obj(*source).name();
                let rule = rule.replace("{this}", name);
                // the source's card, for its art (`AbilityView.sourceCard`)
                let source_card = cards_view(game, &[*source]).as_object().and_then(|m| m.values().next().cloned());
                cards.insert(
                    r.clone(),
                    json!({"id": r, "name": name, "sourceName": name, "sourceCard": source_card,
                           "rules": [rule], "cardTypes": [], "superTypes": [], "subTypes": [], "manaCost": [],
                           "power": "", "toughness": "", "expansionSetCode": "", "cardNumber": ""}),
                );
            }
            let targets: Vec<String> = cards.keys().cloned().collect();
            json!({"method": "GAME_TARGET", "data": {
                "message": "Pick triggered ability (goes to the stack first)", "flag": true,
                "cardsView1": cards, "targets": targets, "min": 0, "max": 0,
                "options": {"queryType": "PICK_ABILITY"}}})
        }
        Query::ChooseMode { modes } => {
            let item = game.unpaid.and_then(|at| game.stack.get(at)).or(game.resolving_item.as_ref());
            // a triggered ability going on the stack chooses its mode before it's there: named by its source
            let (item, r) = match (item, game.moding.as_ref()) {
                (None, Some(t)) => (Some(t), playmat_engine::replay::reference(game, t.card)),
                (i, _) => (i, i.map(|i| playmat_engine::view::stack_ref(game, i.card)).unwrap_or_else(|| "S0".into())),
            };
            let texts = item.map(|i| playmat_engine::view::mode_texts(game, i)).unwrap_or_default();
            let mut choices = Map::new();
            for k in modes {
                let text = texts.get(*k).cloned().unwrap_or_else(|| format!("Mode {}", k + 1));
                choices.insert(format!("{r}sm{k}"), json!(text));
            }
            let message = match &game.mode_prompt {
                Some(mp) => {
                    if mp.can_end {
                        choices.insert("MD".into(), json!("Done"));
                    }
                    if mp.max_paws > 0 {
                        format!("Choose mode (selected {} of {} {{P}})", mp.paws_used, mp.max_paws)
                    } else {
                        format!("Choose mode (selected {} of {}, min {})", mp.selected, mp.max, mp.min)
                    }
                }
                None => "Choose mode".into(),
            };
            json!({"method": "GAME_CHOOSE_ABILITY", "data": {"choices": choices, "message": message}})
        }
        Query::Amount { min, max } => {
            // announced while casting or activating (before anything resolves) the player may back out (#610);
            // like Java's `HumanPlayer.announceXOrCancel`, `canCancel` is only sent when it's true
            let mut options = json!({"queryType": "AMOUNT"});
            if game.resolving_item.is_none() && !game.stack.is_empty() {
                options["canCancel"] = json!(true);
            }
            json!({"method": "GAME_GET_AMOUNT", "data": {
                "message": format!("Announce the value for X{}", about(game)), "flag": false, "min": min, "max": max,
                "options": options}})
        }
        Query::MultiAmount { defaults, ranges, min, max, source, items } => {
            // `CombatGroup.assignDamageToBlockers`: each row names its creature, the header the attacker
            let creature = |o: ObjId| {
                let (p, t) = game.power_toughness(o);
                format!("{}, P/T: {}/{}", object_html(game, o), p, t)
            };
            let messages: Vec<Value> = ranges
                .iter()
                .enumerate()
                .map(|(i, (lo, hi))| {
                    let text = items.get(i).map(|o| creature(*o)).unwrap_or_else(|| format!("Amount {}", i + 1));
                    json!({"message": text, "min": lo, "max": hi,
                           "defaultValue": defaults.get(i).copied().unwrap_or(*lo)})
                })
                .collect();
            let trample = min < max;
            let (title, header) = match source {
                Some(a) => {
                    let header = format!("Assign combat damage among creatures blocking {}", creature(*a));
                    if trample {
                        (
                            "Assign combat damage (with trample)",
                            format!("{header} (Unassigned damage tramples through)"),
                        )
                    } else {
                        ("Assign combat damage", header)
                    }
                }
                None => ("Divide the amount", String::new()),
            };
            json!({"method": "GAME_GET_MULTI_AMOUNT", "data": {"messages": messages, "min": min, "max": max,
                "options": {"title": title, "header": header, "canCancel": false,
                            "queryType": "MULTI_AMOUNT"}}})
        }
        Query::Choice { message: m, choices } => {
            // a color for mana being made (`ChoiceColor`): the client's auto-pay answers it with the color it tapped for
            let mana_color = m.starts_with("Select a color of mana");
            let resolved: Vec<String> = if choices.is_empty() {
                if m.starts_with("Choose a creature type") {
                    let skip_wall = m.contains("other than Wall");
                    all_creature_types()
                        .iter()
                        .filter(|t| !skip_wall || t.as_str() != "Wall")
                        .cloned()
                        .collect()
                } else if m == "Card name" {
                    all_card_names().to_vec()
                } else if m == "Land card name" {
                    all_land_card_names().to_vec()
                } else if m == "Nonland card name" {
                    all_nonland_card_names().to_vec()
                } else {
                    Vec::new()
                }
            } else {
                choices.clone()
            };
            let search = resolved.len() > 12;
            json!({"method": "GAME_CHOOSE_CHOICE", "data": {
                "choice": {"message": m, "choices": resolved, "required": true, "searchEnabled": search,
                           "manaColorChoice": mana_color},
                "message": m, "options": {"queryType": "CHOOSE_CHOICE"}}})
        }
        Query::ChooseAbility { .. }
        | Query::Priority { .. }
        | Query::PlayMana { .. }
        | Query::Attackers { .. }
        | Query::Blockers { .. }
        | Query::YesNo { .. } => message("GAME_SELECT", "Play spells and abilities".into(), json!({})),
    }
}

/// Keep or mulligan (`HumanPlayer.chooseMulligan`): `true` mulligans
pub fn mulligan(down_to: usize) -> Value {
    message(
        "GAME_ASK",
        format!("Mulligan <font color=#ffff00>down to {down_to} cards</font>?"),
        json!({"UI.left.btn.text": "Mulligan", "UI.right.btn.text": "Keep", "webPrompt": "mulligan",
               "queryType": "ASK"}),
    )
}

/// A card to put on the bottom after a mulligan (`LondonMulligan`), one at a time
pub fn mulligan_bottom(game: &Game, seat: Seat, more: usize) -> Value {
    let hand = game.player(seat).hand.clone();
    json!({"method": "GAME_TARGET", "data": {
        "message": format!("Select a card ({more} more) to put on the bottom of your library"), "flag": true,
        "targets": refs(game, &hand), "min": 0, "max": 0,
        "options": {"targetZone": "HAND", "chosenTargets": [], "webPrompt": "mulliganBottom",
                    "queryType": "PICK_TARGET"}}})
}

/// Who takes the first turn (`GameImpl.init`), the choosing player's question
pub fn starting_player(seats: usize) -> Value {
    let targets: Vec<String> = (0..seats).map(|s| format!("P{s}")).collect();
    json!({"method": "GAME_TARGET", "data": {
        "message": "Select a starting player", "flag": true, "targets": targets, "min": 0, "max": 0,
        "options": {"webPrompt": "startingPlayer", "queryType": "PICK_TARGET"}}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use playmat_ai::duel::{new_duel, Deck};

    /// The engine takes the triggers it asks about out of `pending`: the prompt lists the ones in the question
    #[test]
    fn trigger_order_lists_the_asked_triggers() {
        let db = playmat_engine::cards();
        let text = "20 Plains\n20 Llanowar Elves\n20 Elvish Mystic";
        let deck = Deck::parse("d", text);
        let game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let a = game.players[0].library[0];
        let b = game.players[0].library[1];
        let q = Query::PickTrigger {
            count: 2,
            triggers: vec![(a, "When {this} enters, draw a card.".into()), (b, "Scry 1.".into())],
        };
        let p = prompt(&game, 0, &q);
        let cards = p["data"]["cardsView1"].as_object().unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(p["data"]["targets"].as_array().unwrap().len(), 2);
        let first = &cards["T0.0"];
        assert_eq!(first["rules"][0], format!("When {} enters, draw a card.", game.obj(a).name()));
        assert_eq!(first["sourceCard"]["name"], game.obj(a).name(), "the source's card, for its art");
    }

    /// A triggered ability choosing its mode isn't on the stack yet (Territorial Kavu's attack trigger): the prompt
    /// shows its modes' texts, and each choice names its source, which the answer maps back to
    #[test]
    fn a_triggers_modes_are_named_by_its_source() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n40 Territorial Kavu");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let kavu = game.players[0].library[0];
        game.move_to(kavu, playmat_engine::state::Zone::Battlefield);
        let k = game.obj(kavu).def.abilities.iter().position(|a| a.trigger_modes().len() == 2).unwrap();
        let zcc = game.obj(kavu).zcc;
        game.moding = Some(playmat_engine::state::StackItem {
            ability: Some((k, zcc)),
            ..playmat_engine::state::StackItem::spell(kavu, 0)
        });
        let p = prompt(&game, 0, &Query::ChooseMode { modes: vec![0, 1] });
        let choices = p["data"]["choices"].as_object().unwrap();
        let r = playmat_engine::replay::reference(&game, kavu);
        assert_eq!(choices[&format!("{r}sm0")], "discard a card. If you do, draw a card.");
        assert_eq!(choices[&format!("{r}sm1")], "exile up to one target card from a graveyard.");
        assert!(crate::ids::is_ref(&format!("{r}sm1")));
    }

    /// The color of mana being made is a mana color choice, which the client's auto-pay answers
    #[test]
    fn a_mana_color_question_is_marked_as_one() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains");
        let game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let colors: Vec<String> = ["White", "Blue", "Black", "Red", "Green"].iter().map(|c| c.to_string()).collect();
        let q = Query::Choice { message: "Select a color of mana to add 1 of it".into(), choices: colors.clone() };
        assert_eq!(prompt(&game, 0, &q)["data"]["choice"]["manaColorChoice"], true);
        let q = Query::Choice { message: "Choose a color".into(), choices: colors };
        assert_eq!(prompt(&game, 0, &q)["data"]["choice"]["manaColorChoice"], false);
    }

    /// "Choose a card name" (Pithing Needle) comes from the engine with no choices: the host lists the names
    #[test]
    fn a_card_name_question_lists_the_names() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains");
        let game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let cards: Vec<_> = ["Island", "Shock"].iter().map(|n| db.get(n).unwrap()).collect();
        for (message, want) in [
            ("Card name", json!(["Island", "Shock"])),
            ("Land card name", json!(["Island"])),
            ("Choose a nonland card name", json!(["Shock"])),
        ] {
            let q = Query::Choice { message: message.into(), choices: Vec::new() };
            let mut p = prompt(&game, 0, &q);
            offer_names(&mut p, &q, &cards);
            assert_eq!(p["data"]["choice"]["choices"], want);
            assert_eq!(p["data"]["choice"]["searchEnabled"], true);
        }
        // any other choice is left as the engine asked it
        let q = Query::Choice { message: "Choose a color".into(), choices: Vec::new() };
        let mut p = prompt(&game, 0, &q);
        offer_names(&mut p, &q, &cards);
        assert_eq!(p["data"]["choice"]["choices"], json!([]));
    }

    /// A target question says what it targets, from what it can pick
    #[test]
    fn a_target_question_names_its_kind() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let lib = game.players[0].library.clone();
        let elf = *lib.iter().find(|c| game.obj(**c).name() == "Llanowar Elves").unwrap();
        let land = *lib.iter().find(|c| game.obj(**c).name() == "Plains").unwrap();
        game.move_to(elf, Zone::Battlefield);
        game.move_to(land, Zone::Battlefield);
        let text = |game: &Game, players: Vec<Seat>, objs: Vec<ObjId>| {
            let p = prompt(game, 0, &Query::Target { players, objs, required: true });
            p["data"]["message"].as_str().unwrap().to_string()
        };
        assert_eq!(text(&game, vec![0, 1], vec![elf]), "Select any target");
        assert_eq!(text(&game, vec![], vec![elf]), "Select target creature");
        assert_eq!(text(&game, vec![1], vec![]), "Select target player");
        assert_eq!(text(&game, vec![], vec![elf, land]), "Select target permanent");
        assert_eq!(text(&game, vec![], vec![land]), "Select target land");
    }

    /// A library search shows the whole library, with only the cards of the filter to pick
    #[test]
    fn a_library_search_shows_the_whole_library() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "10 Plains\n10 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let library = game.players[0].library.clone();
        let plains: Vec<ObjId> = library.iter().copied().filter(|c| game.obj(*c).name() == "Plains").collect();
        game.searching = Some((library.clone(), vec![plains[0]]));
        let p = prompt(&game, 0, &Query::Cards { objs: plains[1..].to_vec(), required: false });
        assert_eq!(p["data"]["cardsView1"].as_object().unwrap().len(), library.len());
        assert_eq!(p["data"]["options"]["possibleTargets"].as_array().unwrap().len(), plains.len());
        assert_eq!(p["data"]["options"]["chosenTargets"], json!([reference(&game, plains[0])]));
    }

    /// Cards in the asker's hand are picked in the hand (`TargetCardInHand`): no chooser
    #[test]
    fn a_discard_is_picked_in_the_hand() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let hand = game.players[0].hand.clone();
        assert!(!hand.is_empty());
        let p = prompt(&game, 0, &Query::Cards { objs: hand.clone(), required: true });
        assert!(p["data"].get("cardsView1").is_none(), "{p}");
        assert_eq!(p["data"]["options"]["targetZone"], "HAND");
        assert_eq!(p["data"]["targets"], json!(refs(&game, &hand)));
    }

    /// Whom an attacker attacks is worded as Java's `TargetDefender`: the client answers it with the one opponent
    #[test]
    fn the_defender_question_says_to_attack() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let q = Query::Target { players: vec![1], objs: Vec::new(), required: true };
        assert_eq!(prompt(&game, 0, &q)["data"]["message"], "Select target player");
        game.asking_defender = true;
        assert_eq!(prompt(&game, 0, &q)["data"]["message"], "Select player, planeswalker, or battle to attack");
    }

    /// An optional trigger's target question says so (`HumanPlayer.chooseTarget`'s `optionalTrigger`): the client
    /// tells the player the "may" comes when it resolves
    #[test]
    fn an_optional_triggers_target_question_is_marked() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let q = Query::Target { players: vec![1], objs: Vec::new(), required: true };
        assert!(prompt(&game, 0, &q)["data"]["options"].get("optionalTrigger").is_none());
        game.targeting_optional_trigger = true;
        assert_eq!(prompt(&game, 0, &q)["data"]["options"]["optionalTrigger"], true);
    }

    /// Crew picks creatures on the battlefield (no modal chooser) and shows `(selected power X of N)` for auto-crew
    #[test]
    fn crew_is_picked_on_the_battlefield_with_selected_power() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let elves: Vec<ObjId> = game.players[0]
            .library
            .iter()
            .copied()
            .filter(|c| game.obj(*c).name() == "Llanowar Elves")
            .take(2)
            .collect();
        for &e in &elves {
            game.move_to(e, Zone::Battlefield);
        }
        game.crewing = Some(playmat_engine::state::CrewPrompt {
            saddle: false,
            need: 4,
            selected_power: 0,
            chosen: vec![],
            confirmed: false,
        });
        let p = prompt(&game, 0, &Query::Cards { objs: elves.clone(), required: false });
        assert!(p["data"].get("cardsView1").is_none(), "{p}");
        assert_eq!(p["data"]["options"]["targetZone"], "BATTLEFIELD");
        assert!(p["data"]["message"].as_str().unwrap().contains("(selected power 0 of 4)"));
        assert!(p["data"]["options"].get("UI.right.btn.text").is_none());

        game.crewing = Some(playmat_engine::state::CrewPrompt {
            saddle: false,
            need: 4,
            selected_power: 1,
            chosen: vec![elves[0]],
            confirmed: false,
        });
        let p = prompt(&game, 0, &Query::Cards { objs: vec![elves[1]], required: false });
        assert!(p["data"]["message"].as_str().unwrap().contains("(selected power 1 of 4)"));
        assert_eq!(p["data"]["options"]["UI.right.btn.text"], "Cancel");

        game.crewing = Some(playmat_engine::state::CrewPrompt {
            saddle: false,
            need: 4,
            selected_power: 4,
            chosen: vec![elves[0]],
            confirmed: false,
        });
        let p = prompt(&game, 0, &Query::Cards { objs: vec![elves[1]], required: false });
        assert!(p["data"]["message"].as_str().unwrap().contains("(selected power 4 of 4)"));
        assert_eq!(p["data"]["options"]["chosenTargets"], json!([reference(&game, elves[0])]));
        assert_eq!(p["data"]["options"]["UI.right.btn.text"], "Done");
    }

    /// Other battlefield card choices (sacrifice, tap, blight) stay on the battlefield instead of opening a chooser
    #[test]
    fn battlefield_card_choice_stays_on_battlefield() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let elf = *game.players[0].library.iter().find(|c| game.obj(**c).name() == "Llanowar Elves").unwrap();
        game.move_to(elf, Zone::Battlefield);
        let p = prompt(&game, 0, &Query::Cards { objs: vec![elf], required: true });
        assert!(p["data"].get("cardsView1").is_none(), "{p}");
        assert_eq!(p["data"]["options"]["targetZone"], "BATTLEFIELD");
        assert_eq!(p["data"]["message"], "Select a creature");
    }

    /// Surveil and library-order prompts carry explicit instructions, keep all shown cards visible with chosen
    /// highlighted, and set Done whenever optional (#581)
    #[test]
    fn surveil_and_library_order_prompts_explain_the_choice_and_keep_done() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let top2: Vec<ObjId> = game.players[0].library.iter().take(2).copied().collect();

        game.card_prompt = Some(Box::new(playmat_engine::state::CardPrompt {
            message: "Select cards to PUT into your GRAVEYARD (Surveil)".into(),
            shown: top2.clone(),
            chosen: vec![top2[0]],
        }));
        let p = prompt(&game, 0, &Query::Cards { objs: vec![top2[1]], required: false });
        assert!(p["data"]["message"].as_str().unwrap().contains("PUT into your GRAVEYARD (Surveil)"));
        assert_eq!(p["data"]["cardsView1"].as_object().unwrap().len(), 2);
        assert_eq!(p["data"]["options"]["chosenTargets"], json!([reference(&game, top2[0])]));
        assert_eq!(p["data"]["options"]["possibleTargets"].as_array().unwrap().len(), 2);
        assert_eq!(p["data"]["options"]["UI.right.btn.text"], "Done");

        game.set_card_prompt(
            "Select card ORDER to put on the TOP of your library (last one chosen will be topmost)",
            &top2,
        );
        let p = prompt(&game, 0, &Query::Cards { objs: top2.clone(), required: true });
        assert!(p["data"]["message"].as_str().unwrap().contains("card ORDER to put on the TOP"));
        assert_eq!(p["data"]["flag"], true);
        assert!(p["data"]["options"].get("UI.right.btn.text").is_none());
    }

    /// When a library or graveyard search matches zero cards, possibleTargets is explicitly empty (#489)
    #[test]
    fn empty_search_sends_empty_possible_targets() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        let shown: Vec<ObjId> = game.players[0].library.iter().take(4).copied().collect();

        game.searching = Some((shown.clone(), Vec::new()));
        let p = prompt(&game, 0, &Query::Cards { objs: Vec::new(), required: false });
        assert_eq!(p["data"]["cardsView1"].as_object().unwrap().len(), 4);
        assert_eq!(p["data"]["options"]["possibleTargets"], json!([]));
        assert_eq!(p["data"]["options"]["UI.right.btn.text"], "Done");
        game.searching = None;

        game.set_card_prompt("Select a card from your graveyard", &shown);
        let p = prompt(&game, 0, &Query::Cards { objs: Vec::new(), required: false });
        assert_eq!(p["data"]["cardsView1"].as_object().unwrap().len(), 4);
        assert_eq!(p["data"]["options"]["possibleTargets"], json!([]));
        assert_eq!(p["data"]["options"]["UI.right.btn.text"], "Done");
    }

    #[test]
    fn choose_mode_offers_done_once_minimum_met_and_target_progress_exposes_done() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();

        game.mode_prompt = Some(playmat_engine::state::ModePrompt {
            selected: 1,
            min: 1,
            max: 2,
            can_end: true,
            max_paws: 0,
            paws_used: 0,
        });
        let p = prompt(&game, 0, &Query::ChooseMode { modes: vec![1] });
        assert_eq!(p["data"]["message"], "Choose mode (selected 1 of 2, min 1)");
        assert_eq!(p["data"]["choices"]["MD"], "Done");
        assert_eq!(p["data"]["choices"].as_object().unwrap().len(), 2);
        game.mode_prompt = None;

        let elf = *game.players[0].library.iter().find(|c| game.obj(**c).name() == "Llanowar Elves").unwrap();
        game.move_to(elf, Zone::Battlefield);
        game.target_progress = Some(playmat_engine::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: vec![elf],
            can_done: true,
        });
        let t = prompt(&game, 0, &Query::Target { players: Vec::new(), objs: vec![elf], required: false });
        assert_eq!(t["data"]["options"]["UI.right.btn.text"], "Done");
        assert_eq!(t["data"]["options"]["chosenTargets"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn choice_prompt_populates_creature_types_and_card_names() {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Plains\n20 Llanowar Elves");
        let game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();

        let ct = prompt(&game, 0, &Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() });
        let ct_choices = ct["data"]["choice"]["choices"].as_array().unwrap();
        assert!(ct_choices.iter().any(|v| v == "Wall"));
        assert!(ct_choices.iter().any(|v| v == "Elf"));
        assert_eq!(ct["data"]["choice"]["searchEnabled"], true);

        let no_wall = prompt(
            &game,
            0,
            &Query::Choice { message: "Choose a creature type other than Wall".into(), choices: Vec::new() },
        );
        let nw_choices = no_wall["data"]["choice"]["choices"].as_array().unwrap();
        assert!(!nw_choices.iter().any(|v| v == "Wall"));
        assert!(nw_choices.iter().any(|v| v == "Elf"));
        assert_eq!(no_wall["data"]["choice"]["searchEnabled"], true);

        let names = prompt(&game, 0, &Query::Choice { message: "Card name".into(), choices: Vec::new() });
        let name_choices = names["data"]["choice"]["choices"].as_array().unwrap();
        assert!(name_choices.len() > 1000);
        assert!(name_choices.iter().any(|v| v == "Lightning Bolt"));
        assert_eq!(names["data"]["choice"]["searchEnabled"], true);
    }
}
