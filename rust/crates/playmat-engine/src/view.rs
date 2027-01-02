//! Views (docs/rust/Views.md): what the web client sees, as Java's `JsonCodec` writes a `GameView`, with ids as
//! decision-log references, and the field-by-field comparison with Java's.

use crate::card::{Amount, CardDef, CardType, HintDef};
use crate::replay::reference;
use crate::state::{Game, ObjId, Seat, StackItem, Step, TargetLook, Zone};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::OnceLock;

/// Each card's view as Java builds it out of a game (`new CardView(card)`, written by `CardFactsTest` with
/// `-Dxmage.cardFacts.views`), by name, without its ids: what the engine's card views start from (gzip-compressed).
pub const VIEWS_JSON_GZ: &[u8] = include_bytes!("../cards/views.json.gz");

fn load_templates() -> HashMap<String, Value> {
    use std::io::Read;
    let mut raw = Vec::new();
    let mut dec = flate2::read::GzDecoder::new(VIEWS_JSON_GZ);
    if dec.read_to_end(&mut raw).is_err() {
        return HashMap::new();
    }
    serde_json::from_slice(&raw).unwrap_or_default()
}

fn templates() -> &'static HashMap<String, Value> {
    static T: OnceLock<HashMap<String, Value>> = OnceLock::new();
    T.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::thread::Builder::new()
                .stack_size(8 * 1024 * 1024)
                .spawn(load_templates)
                .ok()
                .and_then(|h| h.join().ok())
                .unwrap_or_else(load_templates)
        }
        #[cfg(target_arch = "wasm32")]
        {
            load_templates()
        }
    })
}

/// The game as Java has it, where it differs: a card entering from a hand while its as-enters choices are asked is
/// still in the hand in Java
pub fn as_java(game: &Game) -> Option<Game> {
    let (id, owner, i) = game.entering_from_hand.filter(|(id, _, _)| game.obj(*id).zone == Zone::Battlefield)?;
    let mut g = game.clone();
    Arc::make_mut(&mut g.battlefield).retain(|x| *x != id);
    let hand = &mut g.player_mut(owner).hand;
    hand.insert(i.min(hand.len()), id);
    g.obj_mut(id).zone = Zone::Hand;
    Some(g)
}

/// Reverse attachment lookup built once per game view so permanent and player attachment queries stay O(1)
/// instead of rescanning `game.battlefield` for each permanent or seat.
struct AttachmentIndex {
    by_host: HashMap<ObjId, Vec<ObjId>>,
    by_player: HashMap<Seat, Vec<ObjId>>,
}

impl AttachmentIndex {
    fn build(game: &Game) -> Self {
        let mut by_host: HashMap<ObjId, Vec<ObjId>> = HashMap::new();
        let mut by_player: HashMap<Seat, Vec<ObjId>> = HashMap::new();
        for &a in game.battlefield.iter() {
            if let Some(host) = game.attached(a) {
                by_host.entry(host).or_default().push(a);
            }
            if let Some(seat) = game.attached_player(a) {
                by_player.entry(seat).or_default().push(a);
            }
        }
        for list in by_host.values_mut() {
            list.sort_by_key(|a| game.obj(*a).attached_at);
        }
        for list in by_player.values_mut() {
            list.sort_by_key(|a| game.obj(*a).attached_at);
        }
        Self { by_host, by_player }
    }

    fn attached_to(&self, host: ObjId) -> &[ObjId] {
        self.by_host.get(&host).map(Vec::as_slice).unwrap_or(&[])
    }

    fn attached_to_player(&self, seat: Seat) -> &[ObjId] {
        self.by_player.get(&seat).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// Per-seat standing priority pass flags exposed on `PlayerView` (`passed*` fields).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassFlags {
    pub passed_turn: bool,
    pub passed_until_end_of_turn: bool,
    pub passed_until_next_main: bool,
    pub passed_until_stack_resolved: bool,
    pub passed_all_turns: bool,
    pub passed_until_end_step_before_my_turn: bool,
}

/// The view `seat`'s client gets of the game, as Java's `GameSessionPlayer.prepareGameView` builds it and `JsonCodec`
/// writes it, with ids as decision-log references. `names` are the players' names, by seat.
pub fn game_view(game: &Game, seat: Seat, names: &[&str]) -> Value {
    game_view_with_passes(game, seat, names, &[])
}

/// Like `game_view`, with per-seat standing pass flags (`PassFlags`, indexed by seat) for `PlayerView`.
pub fn game_view_with_passes(game: &Game, seat: Seat, names: &[&str], passes: &[PassFlags]) -> Value {
    // a card entering from a hand while its as-enters choices are asked is still in the hand in Java
    if let Some(g) = as_java(game) {
        return game_view_with_passes(&g, seat, names, passes);
    }
    let attachments = AttachmentIndex::build(game);
    let name = |s: Option<Seat>| s.and_then(|s| names.get(s)).map(|n| n.to_string()).unwrap_or_default();
    // Emit players in Java's table-order convention ([0, n-1, ..., 1]) so the client's `turnOrderAfter`
    // (which walks backwards from `meIndex`) seats opponents clockwise matching `next_living_seat` (+1 mod n).
    let n = game.seats();
    let seat_order = std::iter::once(0).chain((1..n).rev());
    let players: Vec<Value> = seat_order
        .map(|p| player_view(game, p, seat, names, &attachments, passes.get(p).copied().unwrap_or_default()))
        .collect();
    let mut v = json!({
        "players": players,
        "myPlayerId": format!("P{}", seat),
        "phase": game.step.map(phase_of).unwrap_or(""),
        "step": game.step.map(|s| s.name()).unwrap_or(""),
        "turn": game.turn,
        "activePlayerId": game.active.map(|a| format!("P{}", a)),
        "activePlayerName": name(game.active),
        "priorityPlayerName": name(game.priority),
        // the priority player's, shown to whoever makes their decisions (`GameView.special`: a controlled turn's
        // controller)
        "special": game.special_mana && game.priority.is_some_and(|p| game.turn_controller(p) == seat),
        "rollbackTurnsAllowed": false,
        "attackOption": game.attack_option.as_str(),
        "rangeOfInfluence": "ALL",
        "myHand": cards_view_named(game, &game.player(seat).hand, names),
        "myHelperEmblems": helper_emblems(game),
        "opponentHands": {},
        "watchedHands": {},
        "stack": stack_view(game, names, &attachments),
        "exiles": exiles_view(game, names),
        "combat": combat_view(game, names, &attachments),
        "revealed": revealed_view(game, names),
        "lookedAt": looked_at_view(game, seat, names),
        "companion": companion_view(game, names),
    });
    // `GameSessionPlayer.prepareGameView`: what the priority player can play, to whoever makes their decisions
    if let (Some(_), Some(p)) = (game.step, game.priority.filter(|p| game.turn_controller(*p) == seat)) {
        v["canPlayObjects"] = can_play_objects(game, p);
    }
    // `processControlledPlayers`: the hand of a player whose turn this one controls, as whole cards, by their name
    for (p, _) in game.controlled_by.iter().filter(|(p, c)| *c == seat && *p != seat) {
        let name = names.get(*p).map(|n| n.to_string()).unwrap_or_default();
        v["opponentHands"][name] = cards_view_named(game, &game.player(*p).hand, names);
    }
    // `watchedHands`: hands another player granted permission to see (`ADD_PERMISSION_TO_SEE_HAND_CARDS`)
    for (viewer, owner) in &game.watched_hands {
        if *viewer == seat && *owner != seat {
            let owner_name = names.get(*owner).map(|n| n.to_string()).unwrap_or_default();
            v["watchedHands"][owner_name] = cards_view_named(game, &game.player(*owner).hand, names);
        }
    }
    if let Some((scheme_name, scheme_text)) = &game.active_scheme {
        v["activeScheme"] = json!({"name": scheme_name, "text": scheme_text});
    }
    face_down_exiles(game, seat, names, &mut v);
    face_down_objects(game, seat, names, &mut v);
    v
}

/// A face-down permanent or spell (`BecomesFaceDownCreatureEffect`, `CardView` with `showFaceDown`): to everyone a
/// nameless 2/2 named for how it got there ("Morph", "Manifest"…), with only the face-down rules; to its controller
/// (not in the combat view) "Morph: Name", the card as its other face (and, a permanent, as its original)
fn face_down_objects(game: &Game, seat: Seat, names: &[&str], v: &mut Value) {
    let ids: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .chain(game.stack.iter().map(|t| t.card))
        .filter(|c| {
            let o = game.obj(*c);
            o.face_down && matches!(o.zone, Zone::Battlefield | Zone::Stack) && o.face_up.is_some()
        })
        .collect();
    for id in ids {
        let o = game.obj(id);
        let Some(card) = o.face_up.clone() else { continue };
        let how = o.face_down_as.unwrap_or(crate::card::FaceDown::Morph);
        let kind = how.name();
        let r = reference(game, id);
        let on_stack = o.zone == Zone::Stack;
        // the card as it is, for its controller: its view with the face-down def swapped back
        let mut real = game.clone();
        real.obj_mut(id).def = card.clone();
        // (a spell's other face has no id: "?"; a permanent's is the permanent's)
        let face = card_view(&real, id, if on_stack { "?" } else { &r }, false, names, None);
        let original = card_view(&real, id, &r, false, names, None);
        let has_morph_rule = card.abilities.iter().any(|a| matches!(a, crate::card::AbilityDef::MorphAbility { .. }));
        let is_public_morph = matches!(how, crate::card::FaceDown::Morph | crate::card::FaceDown::Disguise);
        // the face-down rules: its morph or disguise's "becomes a 2/2" (only to its controller when manifested or
        // cloaked), then (a permanent) the infos
        let mut info_rules: Vec<Value> = Vec::new();
        if !on_stack {
            for a in &o.def.abilities {
                if let crate::card::AbilityDef::SimpleStaticAbility { effects, rule, .. } = a {
                    if effects.is_empty() && !rule.is_empty() {
                        info_rules.push(json!(rule));
                    }
                }
            }
        }
        let patch = |x: &mut Value, own: bool| {
            let Value::Object(m) = x else { return };
            let name = if own { format!("{kind}: {}", card.name) } else { kind.to_string() };
            let none = json!({"white": false, "blue": false, "black": false, "red": false, "green": false});
            let mut rules: Vec<Value> = Vec::new();
            if has_morph_rule && (own || is_public_morph) {
                rules.push(json!(
                    "{this} becomes a 2/2 face-down creature, with no text, no name, no subtypes, and no mana cost."
                ));
            }
            rules.extend(info_rules.iter().cloned());
            for (k, val) in [
                ("name", json!(name)),
                ("displayName", json!(name)),
                ("displayFullName", json!(name)),
                ("alternateName", json!(if own { card.name.as_str() } else { kind })),
                ("rules", Value::Array(rules)),
                ("cardTypes", json!(["CREATURE"])),
                ("subTypes", json!([])),
                ("superTypes", json!([])),
                ("color", none.clone()),
                ("frameColor", none),
                ("frameStyle", json!("M15_NORMAL")),
                ("manaCostLeftStr", json!([])),
                ("manaCostRightStr", json!([])),
                ("manaValue", json!(0)),
                ("rarity", json!("SPECIAL")),
                ("imageFileName", json!(kind)),
                // (Java picks among the images from the object's UUID)
                ("imageNumber", json!(1)),
                ("expansionSetCode", json!("XMAGE")),
                ("cardNumber", json!("0")),
                ("usesVariousArt", json!(false)),
                ("faceDown", json!(true)),
                ("transformable", json!(own)),
                ("isToken", json!(false)),
            ] {
                m.insert(k.into(), val);
            }
            for k in ["originalPower", "originalToughness", "originalColorIdentity"] {
                m.remove(k);
            }
            if own {
                m.insert("secondCardFace".into(), face.clone());
            } else {
                m.remove("secondCardFace");
            }
            // a face-down spell is shown as a card, not a spell (`CardView(Spell)` of its face-down card)
            if on_stack {
                for (k, val) in [
                    ("artRect", json!("NORMAL")),
                    ("backFace", json!(false)),
                    ("canAttack", json!(false)),
                    ("canBlock", json!(false)),
                    ("controlledByOwner", json!(o.controller == o.owner)),
                    ("defense", json!("")),
                    ("extraDeckCard", json!(false)),
                    ("flipCard", json!(false)),
                    ("hideInfo", json!(false)),
                    ("inViewerOnly", json!(false)),
                    ("isAbility", json!(false)),
                    ("isChoosable", json!(false)),
                    ("isDoubleFacedCard", json!(false)),
                    ("isSelected", json!(false)),
                    ("isSplitCard", json!(false)),
                    ("loyalty", json!("")),
                    ("originalIsCopy", json!(false)),
                    (
                        "playableStats",
                        json!({"basicCastAbilities": [], "basicManaAbilities": [], "basicPlayAbilities": [], "other": []}),
                    ),
                    ("power", json!("2")),
                    ("rotate", json!(false)),
                    ("startingDefense", json!("")),
                    ("startingLoyalty", json!("")),
                    ("toughness", json!("2")),
                    ("transformed", json!(false)),
                ] {
                    m.entry(k.to_string()).or_insert(val);
                }
                m.insert("mageObjectType".into(), json!("CARD"));
            }
            if !on_stack {
                // a manifested or cloaked card with morph (disguise) is morphed (disguised) too, to be turned up
                // for that cost (`ManifestEffect`'s `setMorphed`, `setDisguised`), but only visible to its controller
                let morph = card.abilities.iter().find_map(|a| match a {
                    crate::card::AbilityDef::MorphAbility { disguise, .. } => Some(*disguise),
                    _ => None,
                });
                for (k, f) in [
                    ("morphed", crate::card::FaceDown::Morph),
                    ("disguised", crate::card::FaceDown::Disguise),
                    ("manifested", crate::card::FaceDown::Manifest),
                    ("cloaked", crate::card::FaceDown::Cloak),
                ] {
                    let also = match (f, morph) {
                        (crate::card::FaceDown::Morph, Some(false)) | (crate::card::FaceDown::Disguise, Some(true)) => {
                            own && matches!(how, crate::card::FaceDown::Manifest | crate::card::FaceDown::Cloak)
                        }
                        _ => false,
                    };
                    m.insert(k.into(), json!(how == f || also));
                }
                if own {
                    m.insert("original".into(), original.clone());
                } else {
                    m.remove("original");
                }
            }
        };
        let own = o.controller == seat;
        if let Some(Value::Array(players)) = v.get_mut("players") {
            for p in players {
                if let Some(x) = p.get_mut("battlefield").and_then(|b| b.get_mut(&r)) {
                    patch(x, own);
                }
            }
        }
        if let Some(x) = v.get_mut("stack").and_then(|s| s.get_mut(&r)) {
            patch(x, own);
        }
        // the combat view is everyone's
        if let Some(Value::Array(groups)) = v.get_mut("combat") {
            for g in groups {
                for side in ["attackers", "blockers"] {
                    if let Some(x) = g.get_mut(side).and_then(|s| s.get_mut(&r)) {
                        patch(x, false);
                    }
                }
            }
        }
    }
}

const FORETOLD: &str = r#"{"rules":[],"power":"","toughness":"","loyalty":"","defense":"","startingLoyalty":"","startingDefense":"","cardTypes":[],"subTypes":[],"superTypes":[],"color":{"white":false,"blue":false,"black":false,"red":false,"green":false},"frameColor":{"white":false,"blue":false,"black":false,"red":false,"green":false},"frameStyle":"M15_NORMAL","manaCostLeftStr":[],"manaCostRightStr":[],"manaValue":0,"rarity":"SPECIAL","mageObjectType":"CARD","isAbility":false,"isToken":false,"imageFileName":"Foretell","imageNumber":1,"extraDeckCard":false,"transformable":false,"transformed":false,"backFace":false,"flipCard":false,"faceDown":true,"isSplitCard":false,"isDoubleFacedCard":false,"artRect":"NORMAL","paid":false,"controlledByOwner":true,"rotate":false,"hideInfo":false,"canAttack":false,"canBlock":false,"inViewerOnly":false,"cardIcons":[],"originalIsCopy":false,"expansionSetCode":"XMAGE","cardNumber":"0","usesVariousArt":false,"gameObject":true,"isChoosable":false,"isSelected":false,"playableStats":{"basicManaAbilities":[],"basicPlayAbilities":[],"basicCastAbilities":[],"other":[]}}"#;

/// Cards exiled face down (foretold, `exiled_face_down`, or `face_down`): masked for everyone who may not inspect
/// them (owner for foretold; permitted `may_play_now` seat for non-foretell face-down exiles).
fn face_down_exiles(game: &Game, seat: Seat, names: &[&str], v: &mut Value) {
    for id in game.exile.iter().copied().filter(|c| {
        let o = game.obj(*c);
        o.foretold_turn.is_some() || o.exiled_face_down || o.face_down
    }) {
        let o = game.obj(id);
        let r = reference(game, id);
        let is_foretold = o.foretold_turn.is_some();
        let label = if is_foretold { "Foretell" } else { "Face Down" };
        let mut card: Value = serde_json::from_str(FORETOLD).unwrap_or_default();
        let can_see = if is_foretold { o.owner == seat } else { game.may_play_now(id, seat) };
        let name = if can_see { format!("{label}: {}", o.def.name) } else { label.to_string() };
        for (k, x) in [
            ("cardId", json!(r)),
            ("id", json!(r)),
            ("ownerId", json!(format!("P{}", o.owner))),
            ("controllerId", json!(format!("P{}", o.owner))),
            ("name", json!(name)),
            ("displayName", json!(name)),
            ("displayFullName", json!(name)),
            ("alternateName", json!(if can_see { o.def.name.as_str() } else { label })),
            ("imageFileName", json!(if is_foretold { "Foretell" } else { "Morph" })),
        ] {
            card[k] = x;
        }
        if can_see {
            card["transformable"] = json!(true);
            card["secondCardFace"] = card_view(game, id, &r, false, names, None);
        }
        let put = |zone: &mut Value| {
            if let Some(Value::Object(m)) = Some(zone).filter(|z| z.get(&r).is_some()) {
                m.insert(r.clone(), card.clone());
            }
        };
        if let Some(Value::Array(players)) = v.get_mut("players") {
            for p in players {
                if let Some(e) = p.get_mut("exile") {
                    put(e);
                }
            }
        }
        if let Some(Value::Array(zones)) = v.get_mut("exiles") {
            for z in zones {
                put(z);
            }
        }
    }
}

/// What the priority player can play now, per object: each ability's reference and its text, in the client's groups
/// (`PlayerImpl.getPlayableObjects`, `PlayableObjectStats`)
fn can_play_objects(game: &Game, seat: Seat) -> Value {
    play_objects(game, crate::rules::playable_abilities(game, seat))
}

/// While the priority player pays mana, leaves only their mana abilities in a `game_view`'s `canPlayObjects`: the
/// client highlights what's listed, and a payment ignores a click on anything else. The hosts call it, since Java
/// lists everything playable then and `game_view` is compared with Java's.
pub fn only_payment_objects(game: &Game, v: &mut Value) {
    if let Some(g) = as_java(game) {
        return only_payment_objects(&g, v);
    }
    if let (true, Some(p), true) = (game.paying_mana, game.priority, v.get("canPlayObjects").is_some()) {
        v["canPlayObjects"] = play_objects(game, crate::rules::payment_abilities(game, p));
    }
}

fn play_objects(game: &Game, abilities: Vec<(ObjId, usize, crate::rules::PlayKind, Option<u8>)>) -> Value {
    use crate::rules::PlayKind;
    let mut objects = Map::new();
    for (id, k, kind, face) in abilities {
        let o = game.obj(id);
        let r = reference(game, id);
        // its card's text at its index, unless effects changed its abilities: then its own
        let changed = printed(&o.def.name).is_some_and(|p| p.abilities.get(k) != o.def.abilities.get(k));
        let card_text = ability_rules(game, id).and_then(|r| r.get(k).cloned()).filter(|t| !t.is_empty());
        let own_text = o
            .def
            .abilities
            .get(k)
            .and_then(|a| {
                a.triggered()
                    .map(|t| t.0.to_string())
                    .or_else(|| a.activated().map(|t| t.0.to_string()))
                    .filter(|t| !t.is_empty())
                    .or_else(|| ability_rule(a))
            })
            .filter(|t| !t.is_empty());
        let text = if changed { own_text.or(card_text) } else { card_text.or(own_text) };
        let name = match face {
            Some(1) => o.def.back.as_ref().map_or(&o.def.name, |b| &b.name),
            _ => &o.def.name,
        };
        let text = match kind {
            PlayKind::Cast => format!("Cast {}", name),
            PlayKind::RoomHalf if k == 2 && o.def.fused => format!("Cast {} fused", o.def.name),
            PlayKind::RoomHalf => format!("Cast {}", o.def.room.get(k).map_or("", |h| h.name.as_str())),
            PlayKind::Adventure => format!("Cast {}", o.def.adventure.as_ref().map_or("", |a| a.name.as_str())),
            PlayKind::Plotted => format!("Cast {} using Plot", name),
            PlayKind::Foretold => {
                let cost = o.def.abilities.iter().find_map(|a| match a {
                    crate::card::AbilityDef::ForetellAbility { cost, .. } => Some(cost.as_str()),
                    _ => None,
                });
                format!("Foretell {}", cost.unwrap_or(""))
            }
            PlayKind::Other if o.def.abilities.get(k) == Some(&crate::card::AbilityDef::SpellAbility) => {
                format!("Cast {}", name)
            }
            PlayKind::Other
                if matches!(o.def.abilities.get(k), Some(crate::card::AbilityDef::FlashbackAbility { .. })) =>
            {
                // (`FlashbackAbility`'s own name, without its reminder)
                match o.def.abilities.get(k) {
                    Some(crate::card::AbilityDef::FlashbackAbility { cost, .. }) => format!("Flashback {}", cost),
                    _ => String::new(),
                }
            }
            PlayKind::Other if matches!(o.def.abilities.get(k), Some(crate::card::AbilityDef::WarpAbility { .. })) => {
                format!("Cast {} with Warp", name)
            }
            // an alternative cast's spell ability is named for its cast mode (`SpellAbility.setSpellName`: "Cast
            // Name using Morph") or its own card name (`AwakenAbility`'s "Name with awaken")
            PlayKind::Other
                if matches!(
                    o.def.abilities.get(k),
                    Some(
                        crate::card::AbilityDef::MorphAbility { .. }
                            | crate::card::AbilityDef::PrototypeAbility { .. }
                            | crate::card::AbilityDef::BestowAbility { .. }
                            | crate::card::AbilityDef::MutateAbility { .. }
                            | crate::card::AbilityDef::DisturbAbility { .. }
                            | crate::card::AbilityDef::AwakenAbility { .. }
                            | crate::card::AbilityDef::WebSlingingAbility { .. }
                            | crate::card::AbilityDef::SneakAbility { .. }
                    )
                ) =>
            {
                match o.def.abilities.get(k) {
                    Some(crate::card::AbilityDef::MorphAbility { disguise: true, .. }) => {
                        format!("Cast {} using Disguise", name)
                    }
                    Some(crate::card::AbilityDef::MorphAbility { .. }) => format!("Cast {} using Morph", name),
                    Some(crate::card::AbilityDef::PrototypeAbility { .. }) => format!("Cast {} using Prototype", name),
                    Some(crate::card::AbilityDef::BestowAbility { .. }) => format!("Cast {} using Bestow", name),
                    Some(crate::card::AbilityDef::MutateAbility { .. }) => format!("Cast {} using Mutate", name),
                    // (the back's spell ability, with the back's name)
                    Some(crate::card::AbilityDef::DisturbAbility { .. }) => format!(
                        "Cast {} using Disturb",
                        o.def.transform_back.as_ref().map_or(name.as_str(), |b| b.name.as_str())
                    ),
                    Some(crate::card::AbilityDef::AwakenAbility { .. }) => format!("Cast {} with awaken", name),
                    Some(crate::card::AbilityDef::WebSlingingAbility { .. }) => {
                        format!("Cast {} with Web-slinging", name)
                    }
                    _ => format!("Cast {} with Sneak", name),
                }
            }
            // `TurnFaceUpAbility`'s rule: "{costs}: Turn this face-down permanent face up."
            PlayKind::Other
                if matches!(o.def.abilities.get(k), Some(crate::card::AbilityDef::TurnFaceUpAbility { .. })) =>
            {
                let mega = matches!(
                    o.def.abilities.get(k),
                    Some(crate::card::AbilityDef::TurnFaceUpAbility { megamorph: true, .. })
                );
                let costs = match o.def.abilities.get(k) {
                    Some(crate::card::AbilityDef::TurnFaceUpAbility { costs, .. }) => costs
                        .iter()
                        .map(|c| match c {
                            crate::card::CostDef::ManaCost { cost } => Some(cost.clone()),
                            _ => None,
                        })
                        .collect::<Option<Vec<String>>>(),
                    _ => None,
                };
                match costs {
                    Some(c) => format!(
                        "{}: Turn this face-down permanent face up{}.",
                        c.concat(),
                        if mega { " and put a +1/+1 counter on it" } else { "" }
                    ),
                    None => text.unwrap_or_default(),
                }
            }
            PlayKind::Land => text.unwrap_or_else(|| format!("Play {}", name)),
            _ => text.unwrap_or_default(),
        };
        // a short line for the client's popup (`PlayableObjectStats.load`)
        let mut text = text.replace("<br>", " ").replace('\n', " ");
        if text.encode_utf16().count() > 50 {
            let cut: Vec<u16> = text.encode_utf16().take(49).collect();
            text = String::from_utf16_lossy(&cut) + "...";
        }
        let group = match kind {
            PlayKind::BasicMana => "basicManaAbilities",
            PlayKind::Land => "basicPlayAbilities",
            PlayKind::Cast | PlayKind::Plotted | PlayKind::Foretold => "basicCastAbilities",
            PlayKind::Other | PlayKind::RoomHalf | PlayKind::Adventure => "other",
        };
        // Sunken Citadel's: the chosen color's symbol in its text
        if let (Some(crate::card::AbilityDef::ColoredManaAbility { color, .. }), true) =
            (o.def.abilities.get(k), text.contains("chosen color."))
        {
            text = text.replace("chosen color.", &format!("chosen color {{{}}}.", color_symbol(*color)));
        }
        let tag = if kind == PlayKind::RoomHalf { "h" } else { "a" };
        let record = json!({"id": format!("{}{}{}", r, tag, k + o.java_ability_offset()), "value": text});
        let part = match kind {
            PlayKind::RoomHalf => Some(format!("{}h{}", r, k)),
            _ => face.map(|f| format!("{}f{}", r, f)),
        };
        for key in std::iter::once(r.clone()).chain(part) {
            let entry = objects.entry(key).or_insert_with(
                || json!({"basicManaAbilities": [], "basicPlayAbilities": [], "basicCastAbilities": [], "other": []}),
            );
            if let Some(Value::Array(list)) = entry.get_mut(group) {
                list.push(record.clone());
            }
        }
    }
    json!({ "objects": objects })
}

/// The exile zones (`GameView.exiles`): the main one, then one per source that exiled cards to its own (exiled until
/// it leaves, for it, its impulse draws), per prepared permanent and per player's adventures. Java keeps its zones in
/// a `HashMap` by random ids, so `compare` puts both sides' in one order and drops the empty ones (and the main zone
/// isn't always first).
fn exiles_view(game: &Game, names: &[&str]) -> Value {
    let mut zones: Vec<(String, Vec<ObjId>)> = vec![(String::new(), Vec::new())];
    for id in crate::replay::exile_order(game) {
        let o = game.obj(id);
        let linked =
            |list: &[(ObjId, u32, ObjId)]| list.iter().rev().find(|(_, _, c)| *c == id).map(|(s, z, _)| (*s, *z));
        let key = if let Some((p, z)) = o.prepared_for {
            format!("prepared {} {}", p.0, z)
        } else if o.on_adventure {
            format!("adventure {}", o.owner)
        } else if o.foretold_turn.is_some() {
            // `ForetellAbility` exiles each card into a zone of its own
            format!("foretell {}", id.0)
        } else if o.warp_from.is_some() {
            format!("warp {}", o.owner)
        } else if let Some((s, z)) =
            o.exiled_with.or_else(|| linked(&game.exiled_until_leaves)).or_else(|| linked(&game.exiled_for_source))
        {
            format!("source {} {}", s.0, z)
        } else {
            String::new()
        };
        match zones.iter_mut().find(|(k, _)| *k == key) {
            Some((_, ids)) => ids.push(id),
            None => zones.push((key, vec![id])),
        }
    }
    Value::Array(zones.iter().map(|(_, ids)| cards_view_named(game, ids, names)).collect())
}

/// Exile zones in one order to compare, by their cards, the empty ones left out (Java's order is its `HashMap`'s)
fn normalize_exiles(v: &mut Value) {
    if let Some(Value::Array(zones)) = v.get_mut("exiles") {
        zones.retain(|z| z.as_object().is_some_and(|m| !m.is_empty()));
        zones.sort_by_key(|z| {
            let mut keys: Vec<String> = z.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
            keys.sort();
            keys.join(",")
        });
    }
}

/// `TurnPhase` of a step
fn phase_of(step: Step) -> &'static str {
    match step {
        Step::Untap | Step::Upkeep | Step::Draw => "BEGINNING",
        Step::PrecombatMain => "PRECOMBAT_MAIN",
        Step::BeginCombat
        | Step::DeclareAttackers
        | Step::DeclareBlockers
        | Step::FirstCombatDamage
        | Step::CombatDamage
        | Step::EndCombat => "COMBAT",
        Step::PostcombatMain => "POSTCOMBAT_MAIN",
        Step::EndTurn | Step::Cleanup => "END",
    }
}

/// `GameView.lookedAt` (`LookedAtView`): what this seat looked at, each titled as a reveal is (Mishra's Bauble's by
/// its id name alone), its cards as `SimpleCardView`s
fn looked_at_view(game: &Game, seat: Seat, names: &[&str]) -> Vec<Value> {
    let stack = view_stack(game);
    game.looked_at
        .iter()
        .filter(|l| l.viewer == seat)
        .map(|l| {
            let at =
                stack.iter().rev().position(|(i, _)| i.card == l.source && i.ability.is_none() && i.delayed.is_none());
            let source = match at {
                Some(i) => format!("S{}", i),
                None => reference(game, l.source),
            };
            let name = if l.bare {
                format!("{} [{}]", game.obj(l.source).def.name, source)
            } else {
                format!("{} [{}] [{}]", game.obj(l.source).def.name, source, l.zcc + 1)
            };
            let mut cards = Map::new();
            for c in &l.cards {
                let rf = reference(game, *c);
                let mut v = card_view(game, *c, &rf, true, names, None);
                v["zone"] = json!(zone_name(game.obj(*c).zone));
                cards.insert(rf, v);
            }
            json!({"name": name, "cards": cards})
        })
        .collect()
}

/// `GameView.revealed` (`RevealedView`): each reveal titled by its source's id name and zone change count
/// (`CardUtil.createObjectRelatedWindowTitle`), its cards with the zones they were revealed from
fn revealed_view(game: &Game, names: &[&str]) -> Vec<Value> {
    let stack = view_stack(game);
    game.revealed
        .iter()
        .map(|r| {
            let at =
                stack.iter().rev().position(|(i, _)| i.card == r.source && i.ability.is_none() && i.delayed.is_none());
            let source = match at {
                Some(i) => format!("S{}", i),
                None => reference(game, r.source),
            };
            // (Java's count is one more: a card starts at 1 in its library)
            let zcc = if r.paren { format!("({})", r.zcc + 1) } else { format!("[{}]", r.zcc + 1) };
            let mut cards = Map::new();
            for (c, zone) in &r.cards {
                let rf = reference(game, *c);
                let mut v = card_view(game, *c, &rf, true, names, None);
                v["zone"] = json!(zone_name(*zone));
                cards.insert(rf, v);
            }
            json!({"name": format!("{} [{}] {}", game.obj(r.source).def.name, source, zcc), "cards": cards})
        })
        .collect()
}

fn zone_name(z: Zone) -> &'static str {
    match z {
        Zone::Hand => "HAND",
        Zone::Library => "LIBRARY",
        Zone::Graveyard => "GRAVEYARD",
        Zone::Battlefield => "BATTLEFIELD",
        Zone::Stack => "STACK",
        Zone::Exile => "EXILED",
        Zone::Command => "COMMAND",
        Zone::Outside => "OUTSIDE",
    }
}

/// `PlayerView`: seat `p` as `viewer` sees it
fn player_view(
    game: &Game,
    p: Seat,
    viewer: Seat,
    names: &[&str],
    attachments: &AttachmentIndex,
    pass: PassFlags,
) -> Value {
    let pl = game.player(p);
    let exile = crate::replay::exile_order(game);
    let mut pool = pl.mana_pool;
    for (m, _, _) in &pl.conditional_pool {
        for k in 0..5 {
            pool.colored[k] += m.colored[k];
        }
        pool.colorless += m.colorless;
    }
    let player_attachments: Vec<Value> =
        attachments.attached_to_player(p).iter().map(|a| json!(reference(game, *a))).collect();
    let mut player = json!({
        "playerId": format!("P{}", p),
        "name": names.get(p).copied().unwrap_or(""),
        "controlled": p == viewer,
        "isHuman": true,
        "life": pl.life,
        "counters": pl.counters.iter().map(|(n, c)| json!({"name": n, "count": c})).collect::<Vec<_>>(),
        "wins": 0,
        "winsNeeded": 0,
        "libraryCount": pl.library.len(),
        "handCount": pl.hand.len(),
        "isActive": game.active == Some(p),
        "hasPriority": game.priority == Some(p),
        "hasLeft": pl.lost,
        "manaPool": {
            "white": pool.colored[0], "blue": pool.colored[1], "black": pool.colored[2],
            "red": pool.colored[3], "green": pool.colored[4], "colorless": pool.colorless,
        },
        "battlefield": battlefield_view(game, p, viewer, names, attachments),
        "graveyard": cards_view_named(game, &pl.graveyard, names),
        "exile": cards_view_named(game, &exile.iter().copied().filter(|c| game.obj(*c).owner == p).collect::<Vec<_>>(), names),
        "attachments": player_attachments,
        "commandList": command_view(game, p, names),
        "designationNames": [],
        "helperCards": {},
        "sideboard": {},
        "passedTurn": pass.passed_turn,
        "passedUntilEndOfTurn": pass.passed_until_end_of_turn,
        "passedUntilNextMain": pass.passed_until_next_main,
        "passedUntilStackResolved": pass.passed_until_stack_resolved,
        "passedAllTurns": pass.passed_all_turns,
        "passedUntilEndStepBeforeMyTurn": pass.passed_until_end_step_before_my_turn,
        "monarch": game.monarch == Some(p),
        "initiative": game.initiative == Some(p),
    });
    if let Some(&team) = game.ally_teams.get(p) {
        player["team"] = json!(team);
        player["isAlly"] = json!(p != viewer && game.is_ally(viewer, p));
    }
    if p == viewer {
        let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for &id in &pl.library {
            let name = &game.obj(id).def.name;
            if !name.is_empty() {
                *counts.entry(name.clone()).or_insert(0) += 1;
            }
        }
        // Keep face-down cards owned by this player that they cannot legally inspect mixed into the list so diffing
        // cannot reveal hidden information (face-down non-foretell exile or opponent-controlled face-down permanents).
        for &id in &exile {
            let o = game.obj(id);
            if o.owner == p && o.face_down && o.foretold_turn.is_none() {
                let name = o.face_up.as_ref().map(|f| f.name.as_str()).unwrap_or(&o.def.name);
                if !name.is_empty() {
                    *counts.entry(name.to_string()).or_insert(0) += 1;
                }
            }
        }
        for &id in game.battlefield.iter() {
            let o = game.obj(id);
            if o.face_down && o.owner == p && o.controller != p {
                let name = o.face_up.as_ref().map(|f| f.name.as_str()).unwrap_or(&o.def.name);
                if !name.is_empty() {
                    *counts.entry(name.to_string()).or_insert(0) += 1;
                }
            }
        }
        player["libraryCards"] = json!(counts);
    }
    if let Some(&top) = pl.library.first() {
        if can_see_top_card(game, p, viewer) {
            let r = reference(game, top);
            player["topCard"] = card_view(game, top, &r, true, names, Some(attachments));
        }
    }
    player
}

/// Whether `viewer` may see the top card of `owner`'s library via static effects such as
/// `PlayWithTheTopCardRevealedEffect` (`Conspicuous Snoop`, `Courser of Kruphix`, `Future Sight`, `Lantern of Insight`)
/// or `LookAtTopCardOfLibraryAnyTimeEffect` (`Bolas's Citadel`, `Mystic Forge`, `Augur of Autumn`).
fn can_see_top_card(game: &Game, owner: Seat, viewer: Seat) -> bool {
    use crate::card::EffectDef;
    game.any_static(|g, src, e| {
        let ctrl = g.obj(src).controller;
        let mut inner = e;
        while let EffectDef::ConditionalContinuousEffect { effect, condition }
        | EffectDef::ConditionalAsThoughEffect { effect, condition } = inner
        {
            if !g.condition_holds(Some(condition), ctrl, src) {
                return false;
            }
            inner = effect.as_ref();
        }
        match inner {
            EffectDef::PlayWithTheTopCardRevealedEffect { all } => *all || ctrl == owner,
            EffectDef::LookAtTopCardOfLibraryAnyTimeEffect => viewer == owner && ctrl == owner,
            _ => false,
        }
    })
}

/// A card view's printing (and its other face's, which shares it): set code, collector number, image number
fn set_printing(v: &mut Value, set: &str, number: &str, image: Option<u32>) {
    let Value::Object(m) = v else { return };
    for face in ["secondCardFace", "leftSplitCard", "rightSplitCard"] {
        if let Some(Value::Object(f)) = m.get_mut(face) {
            f.insert("expansionSetCode".into(), json!(set));
            f.insert("cardNumber".into(), json!(number));
        }
    }
    m.insert("expansionSetCode".into(), json!(set));
    m.insert("cardNumber".into(), json!(number));
    if let Some(n) = image {
        m.insert("imageNumber".into(), json!(n));
    }
}

/// A zone's cards (`CardsView`), by reference
pub fn cards_view(game: &Game, ids: &[ObjId]) -> Value {
    cards_view_named(game, ids, &[])
}

fn cards_view_named(game: &Game, ids: &[ObjId], names: &[&str]) -> Value {
    let mut m = Map::new();
    for id in ids {
        let r = reference(game, *id);
        m.insert(r.clone(), card_view(game, *id, &r, true, names, None));
    }
    Value::Object(m)
}

/// `CardView`: the card's template with its reference, owner and controller (`game_object`: built from the game,
/// not from the card alone, as `original` is)
fn card_view(
    game: &Game,
    id: ObjId,
    r: &str,
    game_object: bool,
    names: &[&str],
    attachments: Option<&AttachmentIndex>,
) -> Value {
    let o = game.obj(id);
    // on the battlefield, the face it's on as a permanent (`PermanentView`): an adventurer without its adventure, an
    // MDFC's played face
    // and its card (`PermanentView.original`): a double-faced card's face on its own
    let permanent = || {
        let kind = if game_object { "permanent" } else { "face" };
        // (a permanent transformed in place has its front face for its card; one that entered transformed its back)
        let front = o.front.as_ref().filter(|f| f.transform_back.is_some() && !game_object && o.transformed_in_place);
        let name = front.map_or(&o.def.name, |f| &f.name);
        (o.zone == Zone::Battlefield).then(|| templates().get(&format!("{}:{}", kind, name)).cloned()).flatten()
    };
    // a prepared permanent's spell, its copy in exile
    let prepared = || o.prepared_for.and_then(|_| templates().get(&format!("prepared:{}", o.def.name)).cloned());
    let mut v = token_view(game, id)
        .or_else(prepared)
        .or_else(permanent)
        // a part cast on its own (a Room's half, an adventure's spell) as a spell
        .or_else(|| {
            (o.zone == Zone::Stack).then(|| templates().get(&format!("spell:{}", o.def.name)).cloned()).flatten()
        })
        .or_else(|| templates().get(&o.def.name).cloned())
        .or_else(|| if game_object { room_view(game, id) } else { room_card(game, id) })
        .unwrap_or_else(|| if o.token { synthetic_token_view(game, id) } else { json!({"name": o.def.name}) });
    place_ids(&mut v, r, &format!("P{}", o.owner), &format!("P{}", o.controller), game_object);
    // the printing the card is in its deck as (a hosted game's deck): its picture
    if let (false, Some((set, number, image))) = (o.token, game.printing(id)) {
        set_printing(&mut v, set, number, image);
    }
    if let Value::Object(m) = &mut v {
        if game_object && o.zone == Zone::Battlefield {
            let name = game.name(id);
            for key in ["name", "displayName", "displayFullName"] {
                m.insert(key.into(), json!(name));
            }
        }
        m.insert("id".into(), json!(r));
        m.entry("cardId").or_insert_with(|| json!(r));
        let mut hints = if game_object { hint_lines(game, id) } else { Vec::new() };
        // `RegenerateSourceEffect` gives the permanent a hint of its shields for the turn
        if game_object && o.zone == Zone::Battlefield && o.regen_shields > 0 {
            hints.push(format!(
                "ICON_GOODRegeneration shields: {} (permanent will be regenerated instead of destroyed)",
                o.regen_shields
            ));
        }
        // a Room's halves: each half's rules get its hints, and a Room permanent's its unlocked doors'
        if game_object && o.zone == Zone::Battlefield {
            if let Some(full) = o.printed_def.as_ref().filter(|f| !f.room.is_empty()) {
                for (half, _) in full.room.iter().zip(o.doors).filter(|(_, u)| *u) {
                    let half_hints = hint_lines_of(game, id, half);
                    hints.extend(half_hints.into_iter().filter(|h| !hints.contains(h)).collect::<Vec<_>>());
                }
            }
        }
        if game_object {
            for (half, key) in o.def.room.iter().zip(["leftSplitRules", "rightSplitRules"]) {
                let half_hints = hint_lines_of(game, id, half);
                if let (false, Some(Value::Array(rules))) = (half_hints.is_empty(), m.get_mut(key)) {
                    rules.push(json!(HINT_START));
                    rules.extend(half_hints.iter().map(|h| json!(h)));
                }
            }
        }
        if let (true, Some(Value::Array(rules))) = (game_object, m.get_mut("rules")) {
            changed_rules(game, id, rules);
            // the ability Can't Stay Away gives what it returns
            if o.exile_instead_of_dying && o.zone == Zone::Battlefield {
                rules.push(json!("If {this} would die, exile it instead."));
            }
        }
        // an adventurer's creature half has the card's hints too
        if let (true, false, Some(Value::Array(rules))) =
            (o.def.adventure.is_some(), hints.is_empty(), m.get_mut("leftSplitRules"))
        {
            rules.push(json!(HINT_START));
            rules.extend(hints.iter().map(|h| json!(h)));
        }
        let restricts = if game_object && o.zone == Zone::Battlefield {
            restriction_hints(game, id, attachments)
        } else {
            Vec::new()
        };
        if let Some(Value::Array(rules)) = m.get_mut("rules") {
            if !hints.is_empty() {
                rules.push(json!(HINT_START));
                rules.extend(hints.into_iter().map(Value::String));
            }
            // a permanent's info comes after its hints, then its restrictions (`PermanentImpl.getRules`)
            if game_object && o.zone == Zone::Battlefield {
                rules.extend(o.info.iter().map(|(_, l)| json!(l)));
                if !restricts.is_empty() {
                    if !rules.iter().any(|r| r.as_str().is_some_and(|t| t.contains(HINT_START))) {
                        rules.push(json!(HINT_START));
                    }
                    rules.extend(restricts.iter().cloned().map(Value::String));
                }
            }
        }
        // `CommanderInfoWatcher`: cast count from command zone and combat damage dealt per victim player.
        if game_object && o.is_commander && game.commander_rules.enabled {
            let cmdr_label = if o.is_signature_spell {
                "Signature Spell"
            } else if game.commander_rules.is_oathbreaker {
                "Oathbreaker"
            } else {
                "Commander"
            };
            let casts = game.player(o.owner).commander_casts.iter().find(|(c, _)| *c == id).map_or(0, |(_, n)| *n);
            let cast_line = if casts > 0 {
                format!(
                    "<b>{cmdr_label}</b> {casts} {} played from the command zone.",
                    if casts == 1 { "time" } else { "times" }
                )
            } else {
                format!("<b>{cmdr_label}</b>")
            };
            let mut extra = vec![cast_line];
            if game.commander_rules.check_commander_damage {
                for victim in 0..game.seats() {
                    if let Some(&(_, dmg)) = game.player(victim).commander_damage.iter().find(|(c, _)| *c == id) {
                        if dmg > 0 {
                            let victim_name = names.get(victim).copied().unwrap_or("");
                            extra.push(format!("<b>{cmdr_label}</b> did {dmg} combat damage to player {victim_name}."));
                        }
                    }
                }
            }
            let entry = m.entry("rules".to_string()).or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(rules) = entry {
                for line in extra {
                    let v = Value::String(line);
                    if !rules.contains(&v) {
                        rules.push(v);
                    }
                }
            }
        }
        if game_object {
            face_hints(game, id, m);
            // a transformed permanent's card's other face is a card of its own, with an id the log doesn't place
            if let Some(Value::Object(f)) =
                m.get_mut("secondCardFace").and_then(|f| f.get_mut("secondCardFace")).filter(|f| f.is_object())
            {
                if o.transformed_in_place && f.get("id").and_then(|i| i.as_str()) == Some(r) {
                    f.insert("id".into(), json!("?"));
                }
            }
        }
        if game_object && o.zone != Zone::Battlefield {
            land_frame(game, id, m);
            cda_power(game, id, m);
            if matches!(o.zone, Zone::Hand | Zone::Command | Zone::Exile | Zone::Graveyard)
                && !o.face_down
                && !o.def.is(CardType::Land)
                && !o.def.cost.unpayable
                && !(o.def.cost.is_empty() && o.def.cost.text.is_empty())
            {
                let effective =
                    crate::rules::modified_cost_for_preview(game, o.controller, id, &o.def, o.def.cost.clone());
                if !effective.same_cost(&o.def.cost) {
                    let base_mv = o.def.cost.mana_value();
                    let eff_mv = effective.mana_value();
                    let change = if eff_mv < base_mv {
                        "reduced"
                    } else if eff_mv > base_mv {
                        "increased"
                    } else {
                        "changed"
                    };
                    m.insert("modifiedManaCostStr".into(), json!(effective.to_symbols()));
                    m.insert("costChange".into(), json!(change));
                }
            }
        }
        if game_object && o.zone == Zone::Battlefield {
            characteristics(game, id, m);
            // a transforming card's front as a permanent has the whole card's color identity
            if o.def.transform_back.is_some() {
                if let Some(c) = templates().get(&o.def.name).and_then(|t| t.get("originalColorIdentity")) {
                    m.insert("originalColorIdentity".into(), c.clone());
                }
            }
            // a face shown again inside its other face (a Pathway's) is the permanent: its subtypes as they are
            let (name, subtypes) = (m.get("name").cloned(), m.get("subTypes").cloned());
            if let Some(Value::Object(f)) =
                m.get_mut("secondCardFace").and_then(|f| f.get_mut("secondCardFace")).filter(|f| f.is_object())
            {
                if f.get("name") == name.as_ref() && f.get("id").and_then(|i| i.as_str()) == Some(r) {
                    if let Some(st) = subtypes {
                        f.insert("subTypes".into(), st);
                    }
                }
            }
            permanent_state(game, id, m);
            let mut icons = permanent_icons(game, id);
            if spell_x(&o.def) {
                icons.push(x_icon(o.cast_x));
            }
            // (`CardView`: its restriction and requirement hints, sorted, as one icon)
            let mut restricts: Vec<String> = restricts
                .iter()
                .map(|r| r.replace("ICON_RESTRICT", "").replace("ICON_REQUIRE", "").trim().to_string())
                .collect();
            if !restricts.is_empty() {
                restricts.sort();
                icons.push(icon("OTHER_HAS_RESTRICTIONS", &restricts.join("<br>"), ""));
            }
            m.insert("cardIcons".into(), Value::Array(icons));
        }
    }
    v
}

/// A characteristic-defining power (Adeline's) applies in every zone (`CardView` of a card in a game)
fn cda_power(game: &Game, id: ObjId, m: &mut Map<String, Value>) {
    use crate::card::{AbilityDef as A, EffectDef as E};
    let o = game.obj(id);
    let amount = o.def.abilities.iter().find_map(|a| match a {
        A::SimpleStaticAbility { effects, .. } => effects.iter().find_map(|e| match e {
            E::SetBasePowerSourceEffect { amount } => Some(amount),
            _ => None,
        }),
        _ => None,
    });
    // and both (Crusader of Odric in hand)
    if cda_counts_creatures(&o.def) {
        set_pt(m, creatures_of(game, o.controller));
    }
    // both, of any count (Pack Rat, Territorial Kavu in hand)
    let both = o.def.abilities.iter().find_map(|a| match a {
        A::SimpleStaticAbility { effects, .. } => effects.iter().find_map(|e| match e {
            E::SetBasePowerToughnessAmountSourceEffect { amount } => Some(amount),
            _ => None,
        }),
        _ => None,
    });
    if let Some(both) = both {
        set_pt(m, game.value(both, o.controller, id, 0));
    }
    let Some(amount) = amount else { return };
    let n = game.value(amount, o.controller, id, 0);
    m.insert("power".into(), json!(n.to_string()));
    if let Some(Value::Object(x)) = m.get_mut("originalPower") {
        x.insert("modifiedBaseValue".into(), json!(n));
        x.insert("boostedValue".into(), json!(n));
        x.insert("cardValue".into(), json!(n.to_string()));
    }
}

/// A power and toughness equal to the creatures you control (`SetBasePowerToughnessSourceEffect`)
fn cda_counts_creatures(def: &CardDef) -> bool {
    use crate::card::{AbilityDef as A, EffectDef as E};
    def.abilities.iter().any(|a| match a {
        A::SimpleStaticAbility { effects, .. } => effects
            .iter()
            .any(|e| matches!(e, E::SetBasePowerToughnessSourceEffect { count } if count == "creatures_you_control")),
        _ => false,
    })
}

fn creatures_of(game: &Game, you: Seat) -> i32 {
    game.battlefield.iter().filter(|b| game.obj(**b).controller == you && game.obj(**b).is(CardType::Creature)).count()
        as i32
}

/// A card's power and toughness set to `n`, before boosts
fn set_pt(m: &mut Map<String, Value>, n: i32) {
    m.insert("power".into(), json!(n.to_string()));
    m.insert("toughness".into(), json!(n.to_string()));
    for k in ["originalPower", "originalToughness"] {
        if let Some(Value::Object(x)) = m.get_mut(k) {
            x.insert("boostedValue".into(), json!(n));
            x.insert("modifiedBaseValue".into(), json!(n));
            x.insert("cardValue".into(), json!(n.to_string()));
        }
    }
}

/// What a card's view of a permanent shows of its state (`CardView(permanent)`): its power and toughness, its
/// counters, loyalty and defense
fn permanent_state(game: &Game, id: ObjId, m: &mut Map<String, Value>) {
    let o = game.obj(id);
    // (a Vehicle's too while it isn't a creature: `CardView` shows any permanent's)
    if game.obj(id).zone == Zone::Battlefield
        && (o.def.types.contains(&CardType::Creature)
            || game.has_type(id, CardType::Creature)
            || o.def.subtypes.iter().any(|t| t == "Vehicle"))
    {
        let (power, toughness) = game.power_toughness(id);
        let (base_power, base_toughness) = game.base_power_toughness(id);
        m.insert("power".into(), json!(power.to_string()));
        m.insert("toughness".into(), json!(toughness.to_string()));
        for (k, n, base) in [("originalPower", power, base_power), ("originalToughness", toughness, base_toughness)] {
            if let Some(Value::Object(x)) = m.get_mut(k) {
                x.insert("boostedValue".into(), json!(n));
                x.insert("modifiedBaseValue".into(), json!(base));
                x.insert("cardValue".into(), json!(base.to_string()));
            }
        }
    }
    // `CardView`: with counters, they're listed, and its loyalty and defense are counted
    let counters: Vec<&(String, i32)> = o.counters.iter().filter(|(_, n)| *n > 0).collect();
    if !counters.is_empty() {
        m.insert("loyalty".into(), json!(o.counter("loyalty").to_string()));
        m.insert("defense".into(), json!(o.counter("defense").to_string()));
        m.insert(
            "counters".into(),
            json!(counters.iter().map(|(n, c)| json!({"name": n, "count": c})).collect::<Vec<_>>()),
        );
    }
}

/// A permanent's characteristics as effects left them: its colors, card types and subtypes (once its definition
/// changed: an animated land, a land given basic land types), a land's frame colors (the mana it can make), and the
/// color identity of what it has now (`ManaUtil.getColorIdentity`)
fn characteristics(game: &Game, id: ObjId, m: &mut Map<String, Value>) {
    const NAMES: [&str; 5] = ["white", "blue", "black", "red", "green"];
    let o = game.obj(id);
    let colors = game.colors(id);
    let five = |has: &dyn Fn(usize) -> bool| -> Value {
        Value::Object(NAMES.iter().enumerate().map(|(i, n)| (n.to_string(), json!(has(i)))).collect())
    };
    m.insert("color".into(), five(&|i| colors.contains(&crate::card::Color::ALL[i])));
    let changed = printed(&o.def.name).is_none_or(|p| !Arc::ptr_eq(&p, &o.def));
    if changed && !o.token {
        let types: Vec<Value> = o.def.types.iter().map(|t| json!(type_name(*t))).collect();
        m.insert("cardTypes".into(), Value::Array(types));
        let subtypes: Vec<Value> = o.def.subtypes.iter().map(|s| json!(subtype_name(s))).collect();
        m.insert("subTypes".into(), Value::Array(subtypes));
    }
    // `AddCardSubTypeSourceEffect`: Skyknight Squire's Knight while it has three counters, Sarkhan's Dragon until
    // end of turn (`Game::added_subtypes`, which the rules read too)
    let added = game.added_subtypes(id);
    if let (false, Some(Value::Array(subtypes))) = (added.is_empty(), m.get_mut("subTypes")) {
        for t in added {
            let t = json!(subtype_name(t));
            if !subtypes.contains(&t) {
                subtypes.push(t);
            }
        }
    }
    // Evolved Sleeper's "becomes a Human Cleric": `AddCardSubTypeSourceEffect` adds the ones it hasn't
    if let (Some(types), Some(Value::Array(subtypes))) = (&o.creature_types, m.get_mut("subTypes")) {
        for t in types {
            let t = json!(subtype_name(t));
            if !subtypes.contains(&t) {
                subtypes.push(t);
            }
        }
    }
    let rules: Vec<String> = m
        .get("rules")
        .and_then(|r| r.as_array())
        .map(|r| r.iter().filter_map(|x| x.as_str()).take_while(|x| *x != HINT_START).map(String::from).collect())
        .unwrap_or_default();
    land_frame(game, id, m);
    // color identity: its colors and the mana symbols of its cost and rules (not their reminder text)
    let mut texts: Vec<String> = rules;
    let strs = |v: Option<&Value>| -> Vec<String> {
        v.and_then(|x| x.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
    };
    texts.extend(strs(m.get("manaCostLeftStr")));
    texts.extend(strs(m.get("manaCostRightStr")));
    // and the back of a double-faced card on its front (`Card.getSecondCardFace`)
    if let Some(Value::Object(f)) = m.get("secondCardFace").filter(|f| f["backFace"] == json!(true)) {
        for k in ["rules", "manaCostLeftStr", "manaCostRightStr"] {
            texts.extend(strs(f.get(k)));
        }
    }

    let mut identity = String::new();
    for (i, c) in ['W', 'U', 'B', 'R', 'G'].iter().enumerate() {
        let has =
            colors.contains(&crate::card::Color::ALL[i]) || texts.iter().any(|t| has_symbol(&strip_italic(t), *c));
        if has {
            identity.push_str(&format!("{{{}}}", c));
        }
    }
    m.insert("originalColorIdentity".into(), json!(if identity.is_empty() { "{C}".to_string() } else { identity }));
}

/// Java's `ManaUtil` regex for a color's mana symbol: `{` up to two characters, the color, up to two, `}`
fn has_symbol(text: &str, c: char) -> bool {
    let b: Vec<char> = text.chars().collect();
    (0..b.len()).any(|i| {
        b[i] == c
            && (1..=3).any(|l| i >= l && b[i - l] == '{' && b[i - l + 1..i].iter().all(|x| *x != '{' && *x != '}'))
            && (1..=3)
                .any(|r| i + r < b.len() && b[i + r] == '}' && b[i + 1..i + r].iter().all(|x| *x != '{' && *x != '}'))
    })
}

/// a rule without its reminder text (`<i>…</i>`)
fn strip_italic(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("<i") {
        out.push_str(&rest[..i]);
        match rest[i..].find("</i>") {
            Some(j) => rest = &rest[i + j + 4..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

fn type_name(t: CardType) -> &'static str {
    match t {
        CardType::Artifact => "ARTIFACT",
        CardType::Battle => "BATTLE",
        CardType::Creature => "CREATURE",
        CardType::Enchantment => "ENCHANTMENT",
        CardType::Instant => "INSTANT",
        CardType::Kindred => "KINDRED",
        CardType::Land => "LAND",
        CardType::Planeswalker => "PLANESWALKER",
        CardType::Sorcery => "SORCERY",
    }
}

/// Java's `SubType` constant for a subtype ("Power-Plant" is `POWER_PLANT`)
fn subtype_name(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect()
}

/// A template's ids in place: `$` (the object's own) becomes its reference `r` (`$f0`, its first face, `rf0`), and
/// the card and each face it shows get the owner, the controller and whether it's the game's object
fn place_ids(v: &mut Value, r: &str, owner: &str, controller: &str, game_object: bool) {
    fn strings(v: &mut Value, r: &str) {
        match v {
            Value::String(t) if t.starts_with('$') && !t.starts_with("$P") => *t = format!("{}{}", r, &t[1..]),
            Value::Array(a) => a.iter_mut().for_each(|x| strings(x, r)),
            Value::Object(m) => m.values_mut().for_each(|x| strings(x, r)),
            _ => {}
        }
    }
    strings(v, r);
    let mut face = Some(v);
    while let Some(Value::Object(m)) = face {
        m.insert("ownerId".into(), json!(owner));
        m.insert("controllerId".into(), json!(controller));
        m.insert("gameObject".into(), json!(game_object));
        face = m.get_mut("secondCardFace").filter(|f| f.is_object());
    }
}

/// A granted ability's rule (`Ability.getRule`), for the abilities effects give
fn ability_rule(a: &crate::card::AbilityDef) -> Option<String> {
    use crate::card::AbilityDef as A;
    Some(
        match a {
            A::FlyingAbility => "Flying",
            A::ReachAbility => "Reach",
            A::HasteAbility => "Haste",
            A::VigilanceAbility => "Vigilance",
            A::TrampleAbility => "Trample",
            A::FirstStrikeAbility => "First strike",
            A::DoubleStrikeAbility => "Double strike",
            A::LifelinkAbility => "Lifelink",
            A::DeathtouchAbility => "Deathtouch",
            A::WitherAbility => "Wither <i>(This deals damage to creatures in the form of -1/-1 counters.)</i>",
            A::InfectAbility => "Infect <i>(This creature deals damage to creatures in the form of -1/-1 counters and to players in the form of poison counters.)</i>",
            A::FearAbility => "Fear",
            A::ShadowAbility => "Shadow",
            A::HorsemanshipAbility => "Horsemanship",
            A::SpaceflightAbility => "Spaceflight",
            A::CanBlockSpaceflightAbility => "Can block creatures with spaceflight",
            A::ProtectionFromChosenPlayerAbility { .. } => "Protection from the chosen player",
            A::SplitSecondAbility => "Split second",
            A::PartnerAbility { .. } => "Partner",
            A::FlankingAbility => "Flanking",
            A::DefenderAbility => "Defender",
            A::MenaceAbility => "Menace",
            A::HexproofAbility => "Hexproof",
            A::ShroudAbility => "Shroud",
            A::IndestructibleAbility => "Indestructible",
            A::FlashAbility => "Flash",
            A::EnchantAbility => "Enchant creature",
            A::WardAbility { rule, .. }
            | A::CascadeAbility { rule }
            | A::ColoredManaAbility { rule, .. }
            | A::HandManaAbility { rule, .. }
            | A::GraveyardAnyColorManaAbility { rule, .. }
            | A::ExhaustManaAbility { rule, .. }
            | A::ManaAbilityWithRider { rule, .. }
            | A::ChancellorRevealAbility { rule, .. }
            | A::OfferingAbility { rule, .. }
            | A::WaterbendAbility { rule, .. }
            | A::AttachableToRestrictedAbility { rule, .. }
            | A::RulebreakerAbility { rule }
            | A::CommanderChooseColorAbility { rule }
            | A::LicidEndAbility { rule, .. }
            | A::SimpleActivatedAbility { rule, .. }
            | A::GiveManaAbilityAndCastSourceAbility { rule, .. }
            | A::EntwineAbility { rule, .. }
            | A::TriggeredAbility { rule, .. }
            | A::SimpleStaticAbility { rule, .. }
                if !rule.is_empty() =>
            {
                return Some(upper_first(rule))
            }
            A::WhiteManaAbility { effects, cost } if effects.is_empty() && cost.is_empty() => "{T}: Add {W}.",
            A::BlueManaAbility { effects, cost } if effects.is_empty() && cost.is_empty() => "{T}: Add {U}.",
            A::BlackManaAbility { effects, cost } if effects.is_empty() && cost.is_empty() => "{T}: Add {B}.",
            A::RedManaAbility { effects, cost } if effects.is_empty() && cost.is_empty() => "{T}: Add {R}.",
            A::GreenManaAbility { effects, cost } if effects.is_empty() && cost.is_empty() => "{T}: Add {G}.",
            A::ColorlessManaAbility { effects, cost, .. } if effects.is_empty() && cost.is_empty() => "{T}: Add {C}.",
            A::AnyColorManaAbility { amount: 1, effects, cost, .. } if effects.is_empty() && cost.is_empty() => {
                "{T}: Add one mana of any color."
            }
            A::CascadeAbility { .. } => "Cascade",
            A::ProtectionFromColorAbility { c } => {
                return Some(format!("Protection from {}", color_name(*c)));
            }
            A::BuybackAbility { cost, rule, .. } => {
                if !rule.is_empty() {
                    return Some(upper_first(rule));
                }
                return (!cost.is_empty()).then(|| format!("Buyback {}", cost));
            }
            A::SkipExtraTurnsAbility { only_opponents, rule } => {
                if !rule.is_empty() {
                    return Some(rule.clone());
                }
                if *only_opponents {
                    "If an opponent would begin an extra turn, that player skips that turn instead."
                } else {
                    "If a player would begin an extra turn, that player skips that turn instead."
                }
            }
            _ => return None,
        }
        .to_string(),
    )
}

fn color_symbol(c: crate::card::Color) -> char {
    use crate::card::Color as C;
    match c {
        C::W => 'W',
        C::U => 'U',
        C::B => 'B',
        C::R => 'R',
        C::G => 'G',
    }
}

fn color_name(c: crate::card::Color) -> &'static str {
    use crate::card::Color as C;
    match c {
        C::W => "White",
        C::U => "Blue",
        C::B => "Black",
        C::R => "Red",
        C::G => "Green",
    }
}

/// A land's frame: the colors of mana it can make (`MageObjectImpl.getFrameColor`, in any zone while the game is on)
fn land_frame(game: &Game, id: ObjId, m: &mut Map<String, Value>) {
    let o = game.obj(id);
    let five = |has: &dyn Fn(usize) -> bool| -> Value {
        const NAMES: [&str; 5] = ["white", "blue", "black", "red", "green"];
        Value::Object(NAMES.iter().enumerate().map(|(i, n)| (n.to_string(), json!(has(i)))).collect())
    };
    let rules: Vec<String> = m
        .get("rules")
        .and_then(|r| r.as_array())
        .map(|r| r.iter().filter_map(|x| x.as_str()).take_while(|x| *x != HINT_START).map(String::from).collect())
        .unwrap_or_default();
    if o.is(CardType::Land) {
        // the mana its mana abilities make
        let mut makes = [false; 5];
        for r in &rules {
            let Some((_, add)) = r.split_once("Add ") else { continue };
            for (i, c) in ["W", "U", "B", "R", "G"].iter().enumerate() {
                makes[i] |= add.contains("any color") || add.contains(&format!("{{{}}}", c));
            }
        }
        // (`getProducableManaTypes`: a chosen color's, and Nykthos's colors with devotion)
        let left = matches!(o.zone, Zone::Graveyard | Zone::Library | Zone::Hand | Zone::Exile);
        let def = if left { printed(&o.def.name).unwrap_or_else(|| o.def.clone()) } else { o.def.clone() };
        for a in &def.abilities {
            match a {
                crate::card::AbilityDef::ColoredManaAbility { color, .. }
                | crate::card::AbilityDef::HandManaAbility { color, .. } => makes[color.index()] = true,
                crate::card::AbilityDef::ManaAbilityWithRider { color: Some(color), .. } => {
                    makes[color.index()] = true;
                }
                crate::card::AbilityDef::NykthosShrineToNyxManaAbility { .. } => {
                    for c in crate::card::Color::ALL {
                        makes[c.index()] |= crate::rules::devotion(game, o.controller, c) > 0;
                    }
                }
                _ => {}
            }
        }
        m.insert("frameColor".into(), five(&|i| makes[i]));
    }
}

/// The printed faces, by name: what a card's abilities were before effects changed its definition
fn printed(name: &str) -> Option<Arc<CardDef>> {
    static DB: OnceLock<HashMap<String, Arc<CardDef>>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut m = HashMap::new();
        let db = crate::cards();
        fn add(m: &mut HashMap<String, Arc<CardDef>>, d: &Arc<CardDef>) {
            m.entry(d.name.clone()).or_insert_with(|| d.clone());
            for f in [&d.adventure, &d.back, &d.transform_back, &d.prepare].into_iter().flatten() {
                add(m, f);
            }
            for f in &d.room {
                add(m, f);
            }
        }
        for d in db.iter() {
            add(&mut m, d);
        }
        m
    })
    .get(name)
    .cloned()
}

/// A permanent's rules as effects changed them: the printed abilities it lost taken out, the ones its definition
/// gained and the ones effects give it added (`Permanent.getAbilities(game).getRules()`)
fn changed_rules(game: &Game, id: ObjId, rules: &mut Vec<Value>) {
    let o = game.obj(id);
    // (a card that left the battlefield is its printed self: what effects gave its permanent is gone)
    if matches!(o.zone, Zone::Graveyard | Zone::Library | Zone::Hand | Zone::Exile)
        && o.def.room.is_empty()
        && printed(&o.def.name).is_some_and(|p| !Arc::ptr_eq(&p, &o.def))
    {
        return;
    }
    if let Some(p) = printed(&o.def.name).filter(|p| !Arc::ptr_eq(p, &o.def)) {
        for a in p.abilities.iter().filter(|a| !o.def.abilities.contains(a)) {
            if let Some(r) = ability_rule(a) {
                rules.retain(|x| x.as_str() != Some(&r));
            }
        }
        // (an ability rewritten in place, Sunken Citadel's for its chosen color, keeps its line)
        for (k, a) in o.def.abilities.iter().enumerate() {
            if !p.abilities.contains(a) {
                if let Some(mut r) = ability_rule(a) {
                    if let Some(&(_, att, _)) = o.granted_attachments.iter().find(|(i, _, _)| *i == k) {
                        r = r.replace("{attached}", &game.name(att));
                    }
                    if !rules.iter().any(|x| x.as_str() == Some(&r)) {
                        rules.push(Value::String(r));
                    }
                }
            }
        }
    }
    for a in game.granted_abilities(id) {
        if let Some(r) = ability_rule(&a) {
            rules.push(Value::String(r));
        }
    }
}

/// A double-faced card's other faces' rules get their own hints (`CardView` of each face)
fn face_hints(game: &Game, id: ObjId, m: &mut Map<String, Value>) {
    let o = game.obj(id);
    let defs: Vec<&Arc<CardDef>> = [
        Some(&o.def),
        o.def.back.as_ref(),
        o.def.transform_back.as_ref(),
        o.front.as_ref(),
        o.front.as_ref().and_then(|f| f.back.as_ref()),
        o.front.as_ref().and_then(|f| f.transform_back.as_ref()),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut face = m.get_mut("secondCardFace").filter(|f| f.is_object());
    while let Some(Value::Object(f)) = face {
        let name = f.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
        if let (Some(def), Some(Value::Array(rules))) = (defs.iter().find(|d| d.name == name), f.get_mut("rules")) {
            let hints = hint_lines_of(game, id, def);
            if !hints.is_empty() && !rules.iter().any(|r| r.as_str() == Some(HINT_START)) {
                rules.push(json!(HINT_START));
                rules.extend(hints.into_iter().map(Value::String));
            }
        }
        face = f.get_mut("secondCardFace").filter(|f| f.is_object());
    }
}

/// A Room permanent's card (`PermanentView.original`): the whole Room's
fn room_card(game: &Game, id: ObjId) -> Option<Value> {
    let full = game.obj(id).printed_def.as_ref().filter(|f| !f.room.is_empty())?;
    templates().get(&full.name).cloned()
}

/// A Room permanent with one door unlocked (`PermanentCard` of a `RoomCard`): the card's view as the unlocked
/// half, its rules the room's, the unlocked half's and the locked half's unlock ability
fn room_view(game: &Game, id: ObjId) -> Option<Value> {
    let o = game.obj(id);
    let full = o.printed_def.as_ref().filter(|f| f.room.len() == 2 && o.zone == Zone::Battlefield)?;
    let mut v = templates().get(&full.name)?.clone();
    let m = v.as_object_mut()?;
    let rules = |k: &str| m.get(k).and_then(|r| r.as_array()).cloned().unwrap_or_default();
    let mut out = rules("rules");
    let mut costs = Vec::new();
    let mut unlocks = Vec::new();
    for (k, side) in ["left", "right"].iter().enumerate() {
        if o.doors[k] {
            out.extend(rules(&format!("{}SplitRules", side)));
            let cost = if k == 0 { "manaCostLeftStr" } else { "manaCostRightStr" };
            costs.extend(rules(cost));
        } else {
            let cost = m.get(&format!("{}SplitCostsStr", side)).and_then(|c| c.as_str()).unwrap_or("");
            unlocks.push(json!(format!(
                "{}: Unlock the {} half. <i>(Activate only as a sorcery, and only if the {} half is locked.)</i>",
                cost, side, side
            )));
        }
    }
    out.extend(unlocks);
    for k in ["Name", "CostsStr", "Rules", "TypeLine"] {
        m.remove(&format!("leftSplit{}", k));
        m.remove(&format!("rightSplit{}", k));
    }
    for k in ["name", "displayName", "displayFullName"] {
        m.insert(k.into(), json!(o.def.name));
    }
    m.insert("rules".into(), Value::Array(out));
    m.insert("manaValue".into(), json!(o.def.cost.mana_value()));
    m.insert("manaCostLeftStr".into(), Value::Array(costs));
    m.insert("manaCostRightStr".into(), json!([]));
    m.insert("isSplitCard".into(), json!(false));
    m.insert("rotate".into(), json!(false));
    Some(v)
}

/// Where a card's hints start in its rules (`HintUtils.HINT_START_MARK`)
const HINT_START: &str = "<br/><hintstart/>";

/// The hints of a card's abilities in a started game, each once (`CardUtil.getCardRulesWithAdditionalInfo`)
fn hint_lines(game: &Game, id: ObjId) -> Vec<String> {
    hint_lines_of(game, id, &game.obj(id).def)
}

/// The hints of one of its faces' abilities
fn hint_lines_of(game: &Game, id: ObjId, def: &CardDef) -> Vec<String> {
    hint_lines_for(game, id, def, None)
}

/// The hints of its abilities, or of its ability `k` alone (`StackAbilityView`)
fn hint_lines_for(game: &Game, id: ObjId, def: &CardDef, k: Option<usize>) -> Vec<String> {
    if game.step.is_none() {
        return Vec::new();
    }
    let o = game.obj(id);
    let you = o.controller;
    let mut out: Vec<String> = Vec::new();
    // (a back face's own hints aren't in its facts: daybound and nightbound add the day's)
    let day_night = |a: &crate::card::AbilityDef| {
        matches!(a, crate::card::AbilityDef::DayboundAbility | crate::card::AbilityDef::NightboundAbility)
    };
    if k.is_none() && def.hints.is_empty() && def.abilities.iter().any(day_night) {
        return vec![day_night_hint(game)];
    }
    for (i, h) in def.hints.iter().enumerate() {
        if k.is_some() && def.hint_abilities.get(i).copied() != k {
            continue;
        }
        let text = match h {
            HintDef::Condition { condition, icons, true_text, false_text, true_color, false_color } => {
                let holds = game.condition_holds(Some(condition), you, id);
                let (text, color) = if holds { (true_text, true_color) } else { (false_text, false_color) };
                let text = upper_first(text.as_deref().unwrap_or(""));
                let text = match color {
                    Some(c) => format!("<font color={}>{}</font>", c, text),
                    None => text,
                };
                let icon = if !*icons {
                    ""
                } else if holds {
                    "ICON_GOOD"
                } else {
                    "ICON_BAD"
                };
                format!("{}{}", icon, text)
            }
            HintDef::Value { name, value } => {
                format!("{}: {}", name, game.value(&Amount::Of(value.clone()), you, id, 0))
            }
            HintDef::Named { name } => named_hint(game, name, you, id),
            HintDef::Unknown { .. } => String::new(),
        };
        if !text.is_empty() && !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The hint classes of their own (`mage.abilities.hint.common`)
fn named_hint(game: &Game, name: &str, you: Seat, id: ObjId) -> String {
    match name {
        "CanPlayAdditionalLandsHint" => {
            let per_turn = crate::rules::lands_per_turn(game, you);
            if per_turn == 1 {
                return String::new();
            }
            let played = game.player(you).lands_played;
            let stats = format!(" (played {} of {})", played, per_turn);
            if played < per_turn {
                format!("ICON_GOODCan play more lands{}", stats)
            } else {
                format!("ICON_BADCan't play lands{}", stats)
            }
        }
        "ClassLevelHint" => match game.obj(id).zone {
            Zone::Battlefield => format!("Class level: {}", game.obj(id).class_level.max(1)),
            _ => String::new(),
        },
        "OpenSideboardHint" => format!(
            "Cards in your sideboard: {} (<i>Right click on battlefield to open player's sideboard at any time</i>)",
            game.player(you).sideboard
        ),
        "DayNightHint" => day_night_hint(game),
        // `CurrentDungeonHint`: the dungeon its controller is in, and the room
        "CurrentDungeonHint" => {
            let dungeon = game
                .command
                .iter()
                .copied()
                .find(|c| game.obj(*c).controller == you && crate::card::dungeon(&game.obj(*c).def.name).is_some());
            match dungeon {
                None => "Current dungeon: not yet entered".into(),
                Some(c) => {
                    let mut text = format!("Current dungeon: {}", crate::log::object(game, c));
                    if let Some(name) = dungeon_room_name(game, c) {
                        text += &format!(", room: {}", name);
                    }
                    text
                }
            }
        }
        _ => String::new(),
    }
}

/// `DayNightHint`
fn day_night_hint(game: &Game) -> String {
    match game.day {
        None => "It's neither day nor night.".into(),
        Some(day) => {
            let spells = game.active.map(|a| game.player(a).spells_cast).unwrap_or(0);
            let changes = if day { spells == 0 } else { spells >= 2 };
            format!(
                "It's currently {}, active player has cast {} spells this turn. It will {} become {} next turn.",
                if day { "day" } else { "night" },
                spells,
                if changes { "" } else { "not" },
                if day { "night" } else { "day" }
            )
        }
    }
}

/// The combat groups (`CombatGroupView`), an attacker each, with its blockers: permanents' views for no player
fn combat_view(game: &Game, names: &[&str], attachments: &AttachmentIndex) -> Value {
    let nobody = Seat::MAX;
    // the groups in the order they attacked; any attacker not in one after them
    let mut order: Vec<&crate::state::CombatGroup> = game.combat_groups.iter().collect();
    let extra: Vec<crate::state::CombatGroup> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            game.obj(*id).attacking.is_some()
                && !game.combat_groups.iter().any(|g| g.attacker == *id && g.left.is_none())
        })
        .map(|attacker| crate::state::CombatGroup { attacker, left: None })
        .collect();
    order.extend(extra.iter());
    let mut groups = Vec::new();
    for g in order {
        let id = g.attacker;
        let o = game.obj(id);
        let (defender, pw, blocked, blockers, here) = match &g.left {
            Some((d, pw, b, bl)) => (*d, *pw, *b, bl.clone(), false),
            None => {
                let Some(d) = o.attacking.filter(|_| o.zone == Zone::Battlefield) else { continue };
                (d, o.attacking_pw.map(|p| p.0), o.blocked, o.blocked_by.clone(), true)
            }
        };
        let (defender_id, defender_name) = match pw {
            Some(pw) if game.obj(pw).zone == Zone::Battlefield => (reference(game, pw), game.obj(pw).def.name.clone()),
            _ => (format!("P{}", defender), names.get(defender).copied().unwrap_or("").to_string()),
        };
        let mut attackers = Map::new();
        if here {
            let r = reference(game, id);
            attackers.insert(r.clone(), permanent_view(game, id, &r, nobody, names, attachments));
        }
        let mut blockers_view = Map::new();
        for b in blockers.iter().copied().filter(|b| game.obj(*b).zone == Zone::Battlefield) {
            let r = reference(game, b);
            blockers_view.insert(r.clone(), permanent_view(game, b, &r, nobody, names, attachments));
        }
        groups.push(json!({
            "attackers": attackers,
            "blockers": blockers_view,
            "isBlocked": blocked,
            "defenderName": defender_name,
            "defenderId": defender_id,
        }));
    }
    Value::Array(groups)
}

/// The stack (`GameView`'s `stack`), by reference from the top: spells as their cards (`SpellView`), abilities as
/// `StackAbilityView`s with their source's view
fn stack_view(game: &Game, names: &[&str], attachments: &AttachmentIndex) -> Value {
    let mut out = Map::new();
    // an ability's source, made once for all its abilities here: 100 triggers of one permanent are 100 copies of it
    let mut sources: HashMap<(ObjId, String), Value> = HashMap::new();
    let mut source_icons: HashMap<ObjId, Vec<Value>> = HashMap::new();
    let mut defs: HashMap<*const CardDef, u64> = HashMap::new();
    for (i, (item, at)) in view_stack(game).into_iter().rev().enumerate() {
        let r = format!("S{}", i);
        // a step's trigger with no targets points at the step's player (`AtStepTriggeredAbility`)
        let pointed;
        let item = match (item.ability.and_then(|(k, _)| game.item_def(item).abilities.get(k)), game.active) {
            (Some(a), Some(p))
                if item.delayed.is_none()
                    && item.targets.iter().all(|t| t.is_empty())
                    && a.triggered().is_some_and(|t| t.2.is_empty())
                    && matches!(a.trigger(), Some(crate::card::Trigger::StepBegins { .. })) =>
            {
                let mut c = item.clone();
                c.targets = vec![vec![crate::state::Target::Player(p)]];
                pointed = c;
                &pointed
            }
            // warp's end-step exile points at the permanent (`FixedTarget`) while it's still that object
            _ if item.delayed.as_ref().is_some_and(|d| !d.warp_exile.is_empty()) && item.targets.is_empty() => {
                let mut c = item.clone();
                let objs = item.delayed.as_ref().map_or(Vec::new(), |d| {
                    d.warp_exile
                        .iter()
                        .filter(|(o, z)| game.obj(*o).zcc == *z)
                        .map(|(o, _)| crate::state::Target::Obj(*o))
                        .collect::<Vec<_>>()
                });
                c.targets = vec![objs];
                pointed = c;
                &pointed
            }
            _ => item,
        };
        let targets: Vec<Value> = item
            .targets
            .iter()
            .flatten()
            .map(|t| match t {
                crate::state::Target::Player(p) => json!(format!("P{}", p)),
                crate::state::Target::Obj(o) => json!(stack_ref(game, *o)),
            })
            .collect();
        let o = game.obj(item.card);
        let paid = at.is_none() || game.unpaid != at || game.mana_paid == at;
        let casting = at.is_some() && game.unpaid == at;
        let mut icons = Vec::new();
        let def = game.item_def(item);
        let spell = item.ability.is_none() && item.delayed.is_none();
        let ability = item.ability.and_then(|(k, _)| def.abilities.get(k));
        // the targets it declares, chosen or not (`CardView.targets`, set when its ability has targets)
        let declared = !item.targets.is_empty()
            || if spell {
                !def.spell.targets.is_empty()
                    || item.modes.iter().any(|k| def.spell.modes.get(*k).is_some_and(|m| !m.targets.is_empty()))
            } else {
                ability.is_some_and(|a| {
                    a.triggered().is_some_and(|t| !t.2.is_empty()) || a.activated().is_some_and(|t| !t.2.is_empty())
                })
            };
        // (an X its costs announce shows once it's announced: before, the cost tag isn't there)
        let announced = paid || item.x != 0;
        let source_x = def.cost.x > 0
            || announced
                && if spell {
                    x_cost(&def.spell.costs)
                } else {
                    ability.and_then(|a| a.activated()).is_some_and(|t| x_cost(t.3))
                };
        if !spell && o.zone == Zone::Battlefield {
            // an ability's view shows its source's icons while it's a permanent
            icons = source_icons.entry(item.card).or_insert_with(|| permanent_icons(game, item.card)).clone();
        }
        if source_x {
            icons.push(x_icon(item.x));
        }
        if !targets.is_empty() {
            icons.push(targets_icon(game, item, names));
        }
        let targets = declared.then_some(targets);
        let v = if item.ability.is_none() && item.delayed.is_none() {
            // a spell: its card's view
            let mut v = card_view(game, item.card, &r, true, names, Some(attachments));
            if let Value::Object(m) = &mut v {
                m.insert("cardId".into(), json!("?"));
                m.insert("mageObjectType".into(), json!("SPELL"));
                // a transforming card's spell is its front face (`Spell` of the face card)
                if o.def.transform_back.is_some() {
                    m.insert("displayFullName".into(), json!(o.def.name));
                    m.insert("isDoubleFacedCard".into(), json!(false));
                    if let Some(c) =
                        templates().get(&format!("face:{}", o.def.name)).and_then(|f| f.get("originalColorIdentity"))
                    {
                        m.insert("originalColorIdentity".into(), c.clone());
                    }
                    if let Some(Value::Object(f)) = m.get_mut("secondCardFace") {
                        f.insert("id".into(), json!("?"));
                        f.insert("cardId".into(), json!("?"));
                    }
                }
                m.insert("paid".into(), json!(paid));
                m.insert("cardIcons".into(), Value::Array(icons));
                if let Some(c) = m.get("color").cloned() {
                    m.insert("frameColor".into(), c);
                }
                if let Some(t) = targets {
                    m.insert("targets".into(), Value::Array(t));
                }
                if let Some(Value::Array(rules)) = m.get_mut("rules") {
                    let k = def.abilities.iter().position(|a| matches!(a, crate::card::AbilityDef::SpellAbility));
                    rules.extend(chosen_modes(game, item, k, casting).into_iter().map(Value::String));
                    rules.extend(targets_on_stack(game, item).into_iter().map(Value::String));
                }
            }
            v
        } else {
            let mut v: Value = serde_json::from_str(STACK_ABILITY).unwrap_or_default();
            let def = game.item_def(item);
            let ability = item.ability.and_then(|(k, _)| def.abilities.get(k));
            let rule = item_rule(game, item).replace("{this}", &game.name(item.card));
            let triggered = item.delayed.is_some() || ability.is_some_and(|a| a.triggered().is_some());
            let kind = if o.token { "ABILITY_STACK_FROM_TOKEN" } else { "ABILITY_STACK_FROM_CARD" };
            // (the decision log places a spell on the stack, not an ability's source; a token gone is nowhere)
            let source_ref = match reference(game, item.card) {
                r if r.starts_with('S') || r.starts_with('?') => {
                    let spell = game
                        .stack
                        .iter()
                        .rev()
                        .position(|t| t.card == item.card && t.ability.is_none() && t.delayed.is_none());
                    let exiled = crate::replay::exile_order(game).iter().position(|x| *x == item.card);
                    match (spell, exiled) {
                        (Some(i), _) => format!("S{}", i),
                        (None, Some(i)) => format!("E{}", i),
                        _ => "?".to_string(),
                    }
                }
                r => r,
            };
            let source = sources
                .entry((item.card, source_ref))
                .or_insert_with_key(|(_, source_ref)| {
                    let mut source = card_view(game, item.card, source_ref, true, names, Some(attachments));
                    source["mageObjectType"] = json!(kind);
                    // (a permanent's card view: `CardView(Permanent)`)
                    // (a permanent's, or its last known one's: a token gone)
                    if o.zone == Zone::Battlefield || o.token && source_ref == "?" {
                        source["bandedCards"] = json!([]);
                        source["controlledByOwner"] = json!(o.owner == o.controller);
                        if o.zone == Zone::Battlefield {
                            if let Value::Object(m) = &mut source {
                                permanent_info(game, item.card, names, m);
                            }
                        }
                    }
                    source
                })
                .clone();
            v["id"] = json!(r);
            let mut rules = vec![rule];
            // what its effects point at when it doesn't target (`StackAbilityView.updateTargets`)
            let own_targets = ability.is_some_and(|a| {
                a.triggered().is_some_and(|t| !t.2.is_empty()) || a.activated().is_some_and(|t| !t.2.is_empty())
            });
            let mut related: Vec<String> = Vec::new();
            if !own_targets {
                for t in item.targets.iter().flatten() {
                    if let crate::state::Target::Obj(id) = t {
                        let name = format!(
                            "<font color='{}'>{} [{}]</font>",
                            tooltip_color(&game.obj(*id).def.colors),
                            game.obj(*id).def.name,
                            stack_ref(game, *id)
                        );
                        if !related.contains(&name) {
                            related.push(name);
                        }
                    }
                }
            }
            if !related.is_empty() {
                rules.push(format!("<i>Related objects: [{}]</i>", related.join(", ")));
            }
            rules.extend(chosen_modes(game, item, item.ability.map(|(k, _)| k), casting));
            if let Some((k, _)) = item.ability.filter(|_| item.delayed.is_none()) {
                let hints = match room_half_ability(game, item.card, k) {
                    Some((half, local)) => hint_lines_for(game, item.card, &half, Some(local)),
                    None => hint_lines_for(game, item.card, def, Some(k)),
                };
                if !hints.is_empty() {
                    rules.push(HINT_START.to_string());
                    rules.extend(hints);
                }
            }
            if related.is_empty() {
                rules.extend(targets_on_stack(game, item));
            }
            v["rules"] = json!(rules);
            v["mageObjectType"] = json!(kind);
            v["abilityType"] = json!(if triggered { "TRIGGERED_NONMANA" } else { "ACTIVATED_NONMANA" });
            if let Some(c) = source.get("counters").cloned() {
                v["counters"] = c;
            }
            // (`GameView.checkPaid`: an ability with no mana to pay is paid)
            let mana = ability.and_then(|a| a.activated()).is_some_and(|t| {
                t.3.iter().any(|c| matches!(c, crate::card::CostDef::ManaCost { cost } if !cost.is_empty()))
            });
            v["paid"] = json!(paid || !mana);
            v["cardIcons"] = Value::Array(icons);
            if let Some(t) = targets {
                v["targets"] = Value::Array(t);
            }
            v["sourceCard"] = source;
            if let Some(key) = alike_key(game, item, &mut defs) {
                v["alikeKey"] = json!(key);
            }
            v
        };
        out.insert(r, v);
    }
    Value::Object(out)
}

/// A trigger about permanents that look like others: the same for each trigger of this ability whose permanents look
/// the same (`Game::target_looks`), for the client to count copies as the host does. `defs` has the cards hashed so far.
fn alike_key(game: &Game, item: &StackItem, defs: &mut HashMap<*const CardDef, u64>) -> Option<String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let looks = game.target_looks(item);
    if !looks.iter().flatten().any(|l| matches!(l, TargetLook::Permanent { .. })) {
        return None;
    }
    let mut h = DefaultHasher::new();
    for group in &looks {
        group.len().hash(&mut h);
        for look in group {
            match look {
                TargetLook::Itself(t) => format!("{t:?}").hash(&mut h),
                TargetLook::Permanent { name, def, token, controller, tapped, attacking, size, counters } => {
                    let card = *defs.entry(Arc::as_ptr(&def.0)).or_insert_with(|| {
                        let mut h = DefaultHasher::new();
                        format!("{:?}", def.0).hash(&mut h);
                        h.finish()
                    });
                    let look = (name, card, token, controller, tapped, attacking, size, counters);
                    format!("{look:?}").hash(&mut h);
                }
            }
        }
    }
    Some(format!("{:x}", h.finish()))
}

/// The restriction hints of a permanent (`PermanentImpl.getRules`): what its restriction effects stop it from
/// doing, with their source, sorted
fn restriction_hints(game: &Game, id: ObjId, attachments: Option<&AttachmentIndex>) -> Vec<String> {
    use crate::card::{AbilityDef as A, EffectDef as E};
    if game.step.is_none() {
        return Vec::new();
    }
    let id_name = |src: ObjId| format!("{} [{}]", game.obj(src).def.name, reference(game, src));
    let mut out = Vec::new();
    let o = game.obj(id);
    // `BlocksIfAbleSourceEffect`'s requirement, from what gave it
    for (_, _, src) in game.must_block_from.iter().filter(|(t, z, _)| *t == id && *z == o.zcc) {
        out.push(format!("ICON_REQUIREMust block any ({} [{}])", game.obj(*src).def.name, stack_ref(game, *src)));
    }
    if game.cant_attack_alone(id) {
        out.push(format!("ICON_RESTRICTCan't attack ({})", id_name(id)));
    }
    for a in &o.def.abilities {
        if matches!(a, A::CantBlockAbility) {
            out.push(format!("ICON_RESTRICTCan't block ({})", id_name(id)));
        }
        if let A::SimpleStaticAbility { effects, .. } = a {
            for e in effects {
                if let E::CantAttackBlockUnlessConditionSourceEffect { condition } = e {
                    if !game.condition_holds(Some(condition), o.controller, id) {
                        out.push(format!("ICON_RESTRICTCan't attack ({})", id_name(id)));
                        out.push(format!("ICON_RESTRICTCan't block ({})", id_name(id)));
                    }
                }
            }
        }
    }
    let mut check_attached = |src: ObjId| {
        for a in &game.obj(src).def.abilities {
            if let A::SimpleStaticAbility { effects, .. } = a {
                if effects.iter().any(|e| matches!(e, E::CantAttackBlockAttachedEffect)) {
                    out.push(format!("ICON_RESTRICTCan't attack ({})", id_name(src)));
                    out.push(format!("ICON_RESTRICTCan't block ({})", id_name(src)));
                }
            }
        }
    };
    match attachments {
        Some(index) => {
            for &src in index.attached_to(id) {
                check_attached(src);
            }
        }
        None => {
            for src in game.battlefield.iter().copied().filter(|s| game.attached(*s) == Some(id)) {
                check_attached(src);
            }
        }
    }
    out.sort();
    out
}

/// `GameLog.getTooltipColorName`
pub(crate) fn tooltip_color(colors: &[crate::card::Color]) -> &'static str {
    use crate::card::Color as C;
    match colors {
        [] => "#94A4BA",
        [_, _, ..] => "#A97A00",
        [C::R] => "Red",
        [C::G] => "Green",
        [C::U] => "Blue",
        [C::W] => "#FDFFE6",
        [C::B] => "Black",
    }
}

/// Every mode's text of a modal spell or ability on the stack, by mode (empty: no texts known)
pub fn mode_texts(game: &Game, item: &crate::state::StackItem) -> Vec<String> {
    if !item.delayed_modes.is_empty() {
        return item.delayed_modes.iter().map(|(s, _)| s.clone()).collect();
    }
    if let Some(rm) = &item.reflexive_modes {
        let o = game.obj(item.card);
        let name = o.printed_def.as_ref().map_or(&o.def.name, |p| &p.name);
        if let Some(arr) = item
            .ability
            .and_then(|(k, _)| templates().get(&format!("modes:{}", name))?.get(k.to_string())?.as_array().cloned())
        {
            let texts: Vec<String> = arr.iter().filter_map(|t| t.as_str().map(str::to_string)).collect();
            if texts.len() == rm.0.len() {
                return texts;
            }
        }
        return (0..rm.0.len()).map(|i| format!("Mode {}", i + 1)).collect();
    }
    let o = game.obj(item.card);
    let name = o.printed_def.as_ref().map_or(&o.def.name, |p| &p.name);
    let k = item.ability.map(|(k, _)| k).or_else(|| {
        game.item_def(item).abilities.iter().position(|a| matches!(a, crate::card::AbilityDef::SpellAbility))
    });
    k.and_then(|k| templates().get(&format!("modes:{}", name))?.get(k.to_string())?.as_array().cloned())
        .map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// A modal spell's or ability's chosen modes (`CardView(Spell)`, `StackAbilityView`), by its ability's index `k`
/// in its card's abilities
fn chosen_modes(game: &Game, item: &crate::state::StackItem, k: Option<usize>, casting: bool) -> Vec<String> {
    let o = game.obj(item.card);
    let name = o.printed_def.as_ref().map_or(&o.def.name, |p| &p.name);
    let Some(texts) = k.and_then(|k| templates().get(&format!("modes:{}", name))?.get(k.to_string())?.as_array())
    else {
        return Vec::new();
    };
    // (a spree spell's modes are chosen with its costs: none before; `Modes.choose` clears them while it asks)
    if casting && item.modes.is_empty() {
        return Vec::new();
    }
    if game.item_def(item).spell.modes.iter().any(|m| m.cost.is_some())
        && item.ability.is_none()
        && item.modes.is_empty()
    {
        return Vec::new();
    }
    let chosen: Vec<usize> = if item.modes.is_empty() { vec![0] } else { item.modes.clone() };
    chosen
        .iter()
        .filter_map(|m| texts.get(*m).and_then(|t| t.as_str()))
        .map(|t| format!("<span color='green'><i>Chosen mode: {}</i></span>", t))
        .collect()
}

/// A room permanent's ability `k` (`rules::room_face`: the unlocked halves' abilities but their spells, after the
/// card's own) as its half's and its index there
fn room_half_ability(game: &Game, id: ObjId, k: usize) -> Option<(Arc<CardDef>, usize)> {
    let o = game.obj(id);
    let full = o.printed_def.as_ref().filter(|f| f.room.len() == 2)?;
    let mut at = full.abilities.len();
    for (h, _) in full.room.iter().zip(o.doors).filter(|(_, u)| *u) {
        for (i, a) in h.abilities.iter().enumerate() {
            if matches!(a, crate::card::AbilityDef::SpellAbility) {
                continue;
            }
            if at == k {
                return Some((h.clone(), i));
            }
            at += 1;
        }
    }
    None
}

/// `Target on stack: Name [id]` for its targets once one is a spell (Java names that spell for each target after)
fn targets_on_stack(game: &Game, item: &crate::state::StackItem) -> Vec<String> {
    let mut found: Option<String> = None;
    let mut out = Vec::new();
    for t in item.targets.iter().flatten() {
        if let crate::state::Target::Obj(id) = t {
            if game.obj(*id).zone == Zone::Stack {
                found = Some(format!("{} [{}]", game.obj(*id).def.name, stack_ref(game, *id)));
            }
        }
        if let Some(f) = &found {
            out.push(format!("<span color='green'><i>Target on stack: {}", f));
        }
    }
    out
}

fn icon(kind: &str, hint: &str, text: &str) -> Value {
    json!({"cardIconType": kind, "text": text, "hint": hint})
}

/// The icon an ability shows on its permanent (`Ability.getIcons(game)`)
fn ability_icon(game: &Game, id: ObjId, a: &crate::card::AbilityDef) -> Option<Value> {
    use crate::card::AbilityDef as A;
    let (kind, hint) = match a {
        A::FlyingAbility => ("ABILITY_FLYING", "Flying"),
        A::ReachAbility => ("ABILITY_REACH", "Reach"),
        A::VigilanceAbility => ("ABILITY_VIGILANCE", "Vigilance"),
        A::TrampleAbility => ("ABILITY_TRAMPLE", "Trample"),
        A::FirstStrikeAbility => ("ABILITY_FIRST_STRIKE", "First Strike"),
        A::DoubleStrikeAbility => ("ABILITY_DOUBLE_STRIKE", "Double Strike"),
        A::LifelinkAbility => ("ABILITY_LIFELINK", "Lifelink"),
        A::DeathtouchAbility => ("ABILITY_DEATHTOUCH", "Deathtouch"),
        A::DefenderAbility => ("ABILITY_DEFENDER", "Defender"),
        A::IndestructibleAbility => ("ABILITY_INDESTRUCTIBLE", "Indestructible"),
        A::HexproofAbility => ("ABILITY_HEXPROOF", "Hexproof from all"),
        A::WardAbility { rule, .. } => {
            return Some(icon("ABILITY_HEXPROOF", &upper_first(strip_italic(rule).trim()), ""));
        }
        A::ClassReminderAbility => {
            let n = game.obj(id).class_level;
            return Some(icon("ABILITY_CLASS_LEVEL", &format!("Current class level: {}", n), &n.to_string()));
        }
        // `CrewAbility`'s icon
        a => {
            let crew = a.activated().and_then(|t| {
                t.3.iter().find_map(|c| match c {
                    crate::card::CostDef::CrewCost { value } => Some(*value),
                    _ => None,
                })
            })?;
            return Some(icon("ABILITY_CREW", &format!("Crew {}", crew), ""));
        }
    };
    Some(icon(kind, hint, ""))
}

/// A permanent's icons from its abilities, printed then gained (`CardView.generateCardIconsForPermanent`)
fn permanent_icons(game: &Game, id: ObjId) -> Vec<Value> {
    let o = game.obj(id);
    o.def
        .abilities
        .iter()
        .cloned()
        // (an ability its own effect already put in its face, Soulstone Sanctuary's vigilance, once)
        .chain(game.granted_abilities(id).into_iter().filter(|a| !o.def.abilities.contains(a)))
        .filter_map(|a| ability_icon(game, id, &a))
        .collect()
}

/// Costs that announce an X: an X in a mana cost, a `SacrificeXTargetCost` (`CardUtil.checkSourceCostsTagExists`)
fn x_cost(costs: &[crate::card::CostDef]) -> bool {
    costs.iter().any(|c| match c {
        crate::card::CostDef::ManaCost { cost } => cost.contains("{X}"),
        crate::card::CostDef::ColoredXCost { .. } => true,
        crate::card::CostDef::SacrificeXTargetCost { .. } => true,
        _ => false,
    })
}

/// A card cast with an X: in its mana cost or its spell's costs
fn spell_x(def: &CardDef) -> bool {
    def.cost.x > 0 || x_cost(&def.spell.costs)
}

/// The X announced for a spell or ability, or for the spell a permanent was cast as
fn x_icon(x: i32) -> Value {
    icon("OTHER_COST_X", &format!("Announced X = {}", x), &format!("x={}", x))
}

/// A stack object's targets, each as its controller's name and its name with its reference (Java's id names,
/// `Name [c3b]`, have their short ids replaced by references when views are compared), sorted
fn targets_icon(game: &Game, item: &crate::state::StackItem, names: &[&str]) -> Value {
    let name = |p: Seat| names.get(p).copied().unwrap_or("").to_string();
    let mut lines: Vec<String> = item
        .targets
        .iter()
        .flatten()
        .map(|t| match t {
            crate::state::Target::Player(p) => name(*p),
            crate::state::Target::Obj(t) => {
                let o = game.obj(*t);
                let p = if matches!(o.zone, Zone::Battlefield | Zone::Stack) { o.controller } else { o.owner };
                format!("{}: {} [{}]", name(p), o.def.name, stack_ref(game, *t))
            }
        })
        .collect();
    lines.sort();
    let n = lines.len();
    icon(
        "OTHER_HAS_TARGETS",
        &format!("Has {} target(s). Move mouse over card to see target arrows:<br><br>{}", n, lines.join("<br>")),
        &format!("T-{}", n),
    )
}

/// A target's reference; a spell on the stack is its stack object's
/// The stack as Java's views show it (`GameImpl.resolve` removes an object after it resolves): with the object
/// resolving where it was, from the bottom, and its index on the stack if it's there (None: the one resolving)
fn view_stack(game: &Game) -> Vec<(&crate::state::StackItem, Option<usize>)> {
    let mut items: Vec<(&crate::state::StackItem, Option<usize>)> =
        game.stack.iter().enumerate().map(|(k, i)| (i, Some(k))).collect();
    if let (Some(item), Some((at, _))) = (&game.resolving_item, game.resolving) {
        let there = game.stack.get(at).is_some_and(|i| i.card == item.card && i.ability == item.ability);
        if !there {
            items.insert(at.min(items.len()), (item, None));
        }
    }
    items
}

/// A stack ability's rule, `{this}` for its source's name
pub fn item_rule(game: &Game, item: &crate::state::StackItem) -> String {
    let def = game.item_def(item);
    let ability = item.ability.and_then(|(k, _)| def.abilities.get(k));
    match (&item.delayed, item.ability) {
        (Some(d), _) => d.rule.clone(),
        // its own rule, or its card's at its index when it has none (an effect's def can reorder them)
        (None, Some((k, _))) => {
            let rule = ability
                .and_then(|a| a.triggered().map(|t| t.0).or_else(|| a.activated().map(|t| t.0)))
                .filter(|r| !r.is_empty())
                .map(str::to_string)
                .or_else(|| ability_rules(game, item.card).and_then(|r| r.get(k).cloned()))
                .or_else(|| ability.and_then(ability_rule))
                .unwrap_or_default();
            game.stack_rule(item, &rule)
        }
        _ => String::new(),
    }
}

pub fn stack_ref(game: &Game, id: ObjId) -> String {
    match view_stack(game)
        .into_iter()
        .map(|(i, _)| i)
        .rev()
        .position(|t| t.card == id && t.ability.is_none() && t.delayed.is_none())
    {
        Some(i) if game.obj(id).zone == Zone::Stack => format!("S{}", i),
        _ => reference(game, id),
    }
}

/// The room a dungeon's venture marker is in
fn dungeon_room_name(game: &Game, id: ObjId) -> Option<String> {
    let d = crate::card::dungeon(&game.obj(id).def.name)?;
    Some(d.rooms.get(game.obj(id).room?)?.name.clone())
}

/// `Dungeon.getRules`: the room it's in, then each room's text (`DungeonRoom.toString`, marked when it's the current
/// room or one it leads to)
fn dungeon_rules(game: &Game, id: ObjId, d: &crate::card::DungeonDef) -> Vec<String> {
    let current = game.obj(id).room;
    let mut rules = vec![match dungeon_room_name(game, id) {
        Some(name) => format!("<i>(Currently in {})</i>", name),
        None => "<i>(Not currently in a room)</i>".into(),
    }];
    for (k, room) in d.rooms.iter().enumerate() {
        let mut prefix = String::new();
        if current == Some(k) {
            prefix += "ICON_DUNGEON_ROOM_CURRENT";
        }
        if current.is_some_and(|c| d.rooms[c].next.contains(&k)) {
            prefix += "ICON_DUNGEON_ROOM_NEXT";
        }
        // `RoomTriggeredAbility.getText`: its rule without the room's name after it, and where it leads
        let rule = d.def.abilities.get(k).and_then(ability_rule).unwrap_or_default();
        let rule = rule.strip_suffix(&format!(" <i>({})</i>", room.name)).unwrap_or(&rule).to_string();
        let mut c = rule.chars();
        let rule = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        let leads: Vec<&str> = room.next.iter().filter_map(|n| d.rooms.get(*n)).map(|r| r.name.as_str()).collect();
        let leads = if leads.is_empty() { String::new() } else { format!(" <i>(Leads to {})</i>", leads.join(" or ")) };
        rules.push(format!("{}{} &mdash; {}{}", prefix, room.name, rule, leads));
    }
    rules
}

/// `GameView.companion`: each player's revealed companion card still outside the game (`RevealedView`)
fn companion_view(game: &Game, names: &[&str]) -> Vec<Value> {
    let mut out = Vec::new();
    for (s, p) in game.players.iter().enumerate() {
        if let Some(cid) = p.companion {
            if game.obj(cid).zone == Zone::Outside {
                let player_name = names.get(s).copied().unwrap_or("");
                out.push(json!({
                    "name": format!("Companion - {player_name}"),
                    "cards": cards_view_named(game, &[cid], names),
                }));
            }
        }
    }
    out
}

/// `PlayerView.commandList`: the commanders (`CommanderView`), dungeons (`DungeonView`), and emblems (`EmblemView`) seat `p` controls
fn command_view(game: &Game, p: Seat, names: &[&str]) -> Vec<Value> {
    game.command
        .iter()
        .enumerate()
        // (the speed designation isn't an emblem)
        .filter(|(_, c)| game.obj(**c).controller == p && !Arc::ptr_eq(&game.obj(**c).def, &crate::rules::speed_def()))
        .map(|(i, c)| {
            let o = game.obj(*c);
            // a commander (`CommanderView` extends `CardView`)
            if o.is_commander {
                let r = format!("C{}", i);
                let mut v = card_view(game, *c, &r, true, names, None);
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("mageObjectType".into(), json!("COMMANDER"));
                    obj.insert("isCommander".into(), json!(true));
                    if !obj.contains_key("playableStats") {
                        obj.insert(
                            "playableStats".into(),
                            json!({"basicManaAbilities": [], "basicPlayAbilities": [], "basicCastAbilities": [], "other": []}),
                        );
                    }
                }
                return v;
            }
            // a dungeon (`DungeonView`)
            if let Some(d) = crate::card::dungeon(&o.def.name) {
                return json!({
                    "id": format!("M{}", i),
                    "name": o.def.name,
                    "imageFileName": "",
                    "imageNumber": 1,
                    "expansionSetCode": o.def.set,
                    "rules": dungeon_rules(game, *c, d),
                    "playableStats": {"basicManaAbilities": [], "basicPlayAbilities": [], "basicCastAbilities": [], "other": []},
                });
            }
            let rules: Vec<String> = o
                .def
                .abilities
                .iter()
                .filter_map(ability_rule)
                .map(|r| {
                    let mut ch = r.chars();
                    ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default()
                })
                .collect();
            // an emblem with a card's abilities (`EmblemOfCard`): the card's printing
            if o.card_emblem {
                let card = templates().get(&format!("permanent:{}", o.def.name));
                let field = |k: &str| card.map(|c| c[k].clone()).filter(|v| !v.is_null());
                return json!({
                    "id": format!("M{}", i),
                    "name": o.def.name,
                    "cardNumber": field("cardNumber").unwrap_or(json!("")),
                    "imageFileName": field("imageFileName").unwrap_or(json!("")),
                    "imageNumber": field("imageNumber").unwrap_or(json!(0)),
                    "usesVariousArt": field("usesVariousArt").unwrap_or(json!(false)),
                    "expansionSetCode": field("expansionSetCode").unwrap_or(json!(o.def.set)),
                    "rules": rules,
                    "playableStats": {"basicManaAbilities": [], "basicPlayAbilities": [], "basicCastAbilities": [], "other": []},
                });
            }
            if o.mode_banner {
                return json!({
                    "id": format!("M{}", i),
                    "name": o.def.name,
                    "mageObjectType": "MODE_BANNER",
                    "isModeBanner": true,
                    "cardNumber": "",
                    "imageFileName": "",
                    "imageNumber": 0,
                    "usesVariousArt": false,
                    "expansionSetCode": "",
                    "rules": rules,
                    "playableStats": {"basicManaAbilities": [], "basicPlayAbilities": [], "basicCastAbilities": [], "other": []},
                });
            }
            json!({
                "id": format!("M{}", i),
                "name": o.def.name,
                "cardNumber": "",
                "imageFileName": "",
                "imageNumber": 0,
                "usesVariousArt": false,
                "expansionSetCode": o.token_image.as_ref().map(|t| t.1.as_str()).unwrap_or(""),
                "rules": rules,
                "playableStats": {"basicManaAbilities": [], "basicPlayAbilities": [], "basicCastAbilities": [], "other": []},
            })
        })
        .collect()
}

/// An object's abilities' rules, in order (from its card's or token's facts)
pub(crate) fn ability_rules(game: &Game, id: ObjId) -> Option<Vec<String>> {
    let o = game.obj(id);
    let key = match &o.token_image {
        Some((class, _, _)) => format!("abilities:token:{}", class),
        None => format!("abilities:{}", o.def.name),
    };
    let rules = templates().get(&key)?.as_array()?;
    let rules: Vec<String> = rules.iter().map(|r| r.as_str().unwrap_or("").to_string()).collect();
    // a land under Leyline of the Guildpact: its basic mana abilities gone, one of any color added last
    // (`Game::update_guildpact`): each ability's rule by the place it had on its own card
    let Some(own) = &o.pre_guildpact else { return Some(rules) };
    Some(
        o.def
            .abilities
            .iter()
            .map(|a| match own.abilities.iter().position(|b| b == a) {
                Some(k) => rules.get(k).cloned().unwrap_or_default(),
                None => match a {
                    crate::card::AbilityDef::AnyColorManaAbility { rule, .. } => rule.clone(),
                    _ => String::new(),
                },
            })
            .collect(),
    )
}

const STACK_ABILITY: &str = r#"{"name":"Ability","rules":[],"power":"","toughness":"","loyalty":"","defense":"","cardTypes":[],"subTypes":[],"superTypes":[],"color":{"white":false,"blue":false,"black":false,"red":false,"green":false},"manaCostLeftStr":[],"manaCostRightStr":[],"manaValue":0,"mageObjectType":"ABILITY_STACK_FROM_CARD","isAbility":false,"abilityType":"TRIGGERED_NONMANA","isToken":false,"imageFileName":"","imageNumber":0,"extraDeckCard":false,"transformable":false,"transformed":false,"backFace":false,"flipCard":false,"faceDown":false,"isSplitCard":false,"isDoubleFacedCard":false,"artRect":"NORMAL","paid":true,"controlledByOwner":true,"rotate":false,"hideInfo":false,"canAttack":false,"canBlock":false,"inViewerOnly":false,"cardIcons":[],"originalIsCopy":false,"id":"?","expansionSetCode":"","cardNumber":"0","usesVariousArt":false,"gameObject":true,"isChoosable":false,"isSelected":false,"playableStats":{"basicManaAbilities":[],"basicPlayAbilities":[],"basicCastAbilities":[],"other":[]}}"#;

/// The helper emblems' view (`GameImpl.initGameDefaultHelperEmblems`, from the game's start): all three have no
/// reference, so the last, day or night's, is the one left
fn helper_emblems(game: &Game) -> Value {
    if game.step.is_none() {
        return json!({});
    }
    let mut v: Value = serde_json::from_str(HELPER_EMBLEM).unwrap_or_default();
    v["rules"] = json!(["Day or night.", HINT_START, day_night_hint(game)]);
    json!({ "?": v })
}

const HELPER_EMBLEM: &str = r#"{"name":"Helper Emblem","displayName":"Helper Emblem","displayFullName":"Helper Emblem","rules":[],"power":"","toughness":"","loyalty":"","defense":"","startingLoyalty":"","startingDefense":"","cardTypes":[],"subTypes":[],"superTypes":[],"color":{"white":false,"blue":false,"black":false,"red":false,"green":false},"frameColor":{"white":false,"blue":false,"black":false,"red":false,"green":false},"frameStyle":"M15_NORMAL","manaCostLeftStr":[],"manaCostRightStr":[],"manaValue":0,"rarity":"SPECIAL","mageObjectType":"EMBLEM","isAbility":false,"isToken":false,"imageFileName":"","imageNumber":1,"extraDeckCard":false,"transformable":false,"transformed":false,"backFace":false,"flipCard":false,"faceDown":false,"isSplitCard":false,"isDoubleFacedCard":false,"artRect":"NORMAL","paid":false,"controlledByOwner":true,"rotate":false,"hideInfo":false,"canAttack":false,"canBlock":false,"inViewerOnly":false,"cardIcons":[],"originalIsCopy":false,"id":"?","expansionSetCode":"XMAGE","cardNumber":"","usesVariousArt":false,"gameObject":true,"isChoosable":false,"isSelected":false,"playableStats":{"basicManaAbilities":[],"basicPlayAbilities":[],"basicCastAbilities":[],"other":[]}}"#;

/// Fallback view for a token whose class isn't present in `views.json.gz`, so it still carries its types, stats,
/// colors, and image lookup metadata instead of collapsing into a blank non-creature permanent.
fn synthetic_token_view(game: &Game, id: ObjId) -> Value {
    let o = game.obj(id);
    let base = o.printed_def.as_ref().unwrap_or(&o.def);
    let set = o.token_image.as_ref().map(|(_, s, _)| s.as_str()).filter(|s| !s.is_empty()).unwrap_or(base.set.as_str());
    let img_name = base.name.strip_suffix(" Token").unwrap_or(&base.name);
    let types: Vec<&str> = base
        .types
        .iter()
        .map(|t| match t {
            CardType::Artifact => "ARTIFACT",
            CardType::Battle => "BATTLE",
            CardType::Creature => "CREATURE",
            CardType::Enchantment => "ENCHANTMENT",
            CardType::Instant => "INSTANT",
            CardType::Kindred => "KINDRED",
            CardType::Land => "LAND",
            CardType::Planeswalker => "PLANESWALKER",
            CardType::Sorcery => "SORCERY",
        })
        .collect();
    let colors = json!({
        "white": base.colors.contains(&crate::card::Color::W),
        "blue": base.colors.contains(&crate::card::Color::U),
        "black": base.colors.contains(&crate::card::Color::B),
        "red": base.colors.contains(&crate::card::Color::R),
        "green": base.colors.contains(&crate::card::Color::G),
    });
    let is_creature = base.types.contains(&CardType::Creature);
    let power = if is_creature { base.power.to_string() } else { String::new() };
    let toughness = if is_creature { base.toughness.to_string() } else { String::new() };
    let mut v = json!({
        "name": base.name,
        "displayName": base.name,
        "displayFullName": base.name,
        "rules": [],
        "power": power,
        "toughness": toughness,
        "loyalty": "",
        "defense": "",
        "startingLoyalty": "",
        "startingDefense": "",
        "cardTypes": types,
        "subTypes": base.subtypes,
        "superTypes": base.supertypes,
        "color": colors,
        "frameColor": colors,
        "frameStyle": "M15_NORMAL",
        "manaCostLeftStr": [],
        "manaCostRightStr": [],
        "manaValue": 0,
        "rarity": "SPECIAL",
        "mageObjectType": "TOKEN",
        "isAbility": false,
        "isToken": true,
    });
    if let Value::Object(m) = &mut v {
        m.insert("imageFileName".into(), json!(img_name));
        m.insert("imageNumber".into(), json!(0));
        m.insert("expansionSetCode".into(), json!(set));
        m.insert("cardNumber".into(), json!(""));
        m.insert("usesVariousArt".into(), json!(false));
        m.insert("extraDeckCard".into(), json!(false));
        m.insert("transformable".into(), json!(false));
        m.insert("transformed".into(), json!(false));
        m.insert("backFace".into(), json!(false));
        m.insert("flipCard".into(), json!(false));
        m.insert("faceDown".into(), json!(false));
        m.insert("isSplitCard".into(), json!(false));
        m.insert("isDoubleFacedCard".into(), json!(false));
        m.insert("artRect".into(), json!("NORMAL"));
        m.insert("paid".into(), json!(false));
        m.insert("controlledByOwner".into(), json!(o.controller == o.owner));
        m.insert("rotate".into(), json!(false));
        m.insert("hideInfo".into(), json!(false));
        m.insert("canAttack".into(), json!(false));
        m.insert("canBlock".into(), json!(false));
        m.insert("inViewerOnly".into(), json!(false));
        m.insert("cardIcons".into(), json!([]));
        m.insert("originalIsCopy".into(), json!(false));
        m.insert("gameObject".into(), json!(true));
        m.insert("isChoosable".into(), json!(false));
        m.insert("isSelected".into(), json!(false));
        m.insert(
            "playableStats".into(),
            json!({"basicManaAbilities": [], "basicPlayAbilities": [], "basicCastAbilities": [], "other": []}),
        );
    }
    v
}

/// A token made from a token class: its class's view, with the image the random pick took (`TokenImpl`)
fn token_view(game: &Game, id: ObjId) -> Option<Value> {
    let o = game.obj(id);
    let (class, set, pick) = o.token_image.as_ref()?;
    let t = templates().get(&format!("token:{}", class))?;
    let mut v = t.get("view")?.clone();
    let images: Vec<(String, u64)> = t
        .get("images")
        .and_then(|i| i.as_array())
        .map(|a| a.iter().filter_map(|x| Some((x.get(0)?.as_str()?.to_string(), x.get(1)?.as_u64()?))).collect())
        .unwrap_or_default();
    let of_set: Vec<&(String, u64)> = images.iter().filter(|(s, _)| s == set).collect();
    let choices: Vec<&(String, u64)> = if of_set.is_empty() { images.iter().collect() } else { of_set };
    if let (Some((s, n)), Value::Object(m)) = (choices.get(*pick as usize), &mut v) {
        m.insert("expansionSetCode".into(), json!(s));
        m.insert("imageNumber".into(), json!(n));
        m.insert("rarity".into(), json!("SPECIAL"));
        m.insert("isToken".into(), json!(true));
        m.insert("ownerId".into(), json!(format!("P{}", o.owner)));
        m.insert("controllerId".into(), json!(format!("P{}", o.controller)));
        // a token made with its size (`CustomIllusionToken(x)`): its class's view is 0/0
        let base = o.printed_def.as_ref().unwrap_or(&o.def);
        if base.types.contains(&CardType::Creature) && m.get("power") == Some(&json!("0")) && base.power != 0 {
            m.insert("power".into(), json!(base.power.to_string()));
            m.insert("toughness".into(), json!(base.toughness.to_string()));
            for (k, n) in [("originalPower", base.power), ("originalToughness", base.toughness)] {
                if let Some(Value::Object(x)) = m.get_mut(k) {
                    x.insert("baseValue".into(), json!(n));
                }
            }
        }
        // `CardView` capitalizes each rule
        if let Some(Value::Array(rules)) = m.get_mut("rules") {
            for x in rules.iter_mut() {
                if let Some(t) = x.as_str() {
                    *x = json!(upper_first(t));
                }
            }
        }
    }
    Some(v)
}

/// A player's permanents (`PermanentView`), by reference
fn battlefield_view(game: &Game, p: Seat, viewer: Seat, names: &[&str], attachments: &AttachmentIndex) -> Value {
    let mut m = Map::new();
    for id in game.all_permanents() {
        // an attachment shows with what it's attached to (`PlayerView.showInBattlefield`)
        let shown_by = match game.attached(id).filter(|t| game.obj(*t).zone == Zone::Battlefield) {
            Some(t) => game.obj(t).controller,
            None => game.obj(id).controller,
        };
        if shown_by == p {
            let r = reference(game, id);
            m.insert(r.clone(), permanent_view(game, id, &r, viewer, names, attachments));
        }
    }
    Value::Object(m)
}

/// A permanent's info lines after the chosen color's, in the order of Java's `HashMap` of them: the protector,
/// prepared
fn permanent_info(game: &Game, id: ObjId, names: &[&str], m: &mut Map<String, Value>) {
    let o = game.obj(id);
    if let Some(Value::Array(rules)) = m.get_mut("rules") {
        if let Some(n) = &o.chosen_name {
            // `ChooseACardNameEffect`
            rules.push(json!(format!("<font color = 'blue'>Chosen name: {n}</font>")));
        }
        if let Some(p) = o.protector {
            let name = names.get(p).copied().unwrap_or("");
            rules.push(json!(format!("Protected by <font color='#20B2AA'>{}</font>", name)));
        }
        if o.prepared_copy.is_some() {
            rules.push(json!("<font color = 'blue'>Prepared</font>"));
        }
    }
}

/// `PermanentView`: the card's view as a permanent, with its state, and (for its controller, or a token) the card
/// it was printed as
fn permanent_view(
    game: &Game,
    id: ObjId,
    r: &str,
    viewer: Seat,
    names: &[&str],
    attachments: &AttachmentIndex,
) -> Value {
    let o = game.obj(id);
    let mut v = card_view(game, id, r, true, names, Some(attachments));
    let controlled = o.controller == viewer;
    let Value::Object(m) = &mut v else { return v };
    // its info lines after the chosen color's, in the order of Java's `HashMap` of them: the protector, prepared
    permanent_info(game, id, names, m);
    m.insert("mageObjectType".into(), json!("PERMANENT"));
    m.insert("tapped".into(), json!(o.tapped));
    m.insert("flipped".into(), json!(false));
    m.insert("phasedIn".into(), json!(!o.phased_out));
    // `Permanent.hasSummoningSickness`: not controlled since the turn began, without haste
    m.insert(
        "summoningSickness".into(),
        json!(o.sick && !game.has_ability(id, &crate::card::AbilityDef::HasteAbility)),
    );
    m.insert("damage".into(), json!(o.damage));
    // what's attached to it, in the order they were attached (`Permanent.getAttachments`), and what it's attached to
    let attached_refs: Vec<Value> = attachments.attached_to(id).iter().map(|a| json!(reference(game, *a))).collect();
    m.insert("attachments".into(), Value::Array(attached_refs));
    if let Some(to) = game.attached(id) {
        m.insert("attachedTo".into(), json!(reference(game, to)));
    } else if let Some(seat) = game.attached_player(id) {
        m.insert("attachedTo".into(), json!(format!("P{}", seat)));
    }
    if let Some(t) = token_view(game, id) {
        // `PermanentView`: a token's original is the token as made, without the game's
        let mut original = t.clone();
        if let Value::Object(x) = &mut original {
            x.insert("id".into(), json!("?"));
            x.insert("gameObject".into(), json!(false));
            for k in ["originalPower", "originalToughness", "originalColorIdentity", "ownerId", "controllerId"] {
                x.remove(k);
            }
        }
        m.insert("original".into(), original);
        m.insert("mageObjectType".into(), json!("TOKEN"));
    } else if o.token {
        // a token copy of a card (`CreateTokenCopyTargetEffect`): the card's view as a token, its original the
        // token as made
        for (k, x) in [("isToken", json!(true)), ("rarity", json!("SPECIAL")), ("originalIsCopy", json!(true))] {
            m.insert(k.into(), x);
        }
        m.insert("mageObjectType".into(), json!("TOKEN"));
        let mut original = card_view(game, id, r, false, names, None);
        if let Value::Object(x) = &mut original {
            for k in
                ["originalPower", "originalToughness", "originalColorIdentity", "ownerId", "controllerId", "cardId"]
            {
                x.remove(k);
            }
            for (k, v) in [
                ("id", json!("?")),
                ("isToken", json!(true)),
                ("mageObjectType", json!("NULL")),
                ("rarity", json!("SPECIAL")),
                ("usesVariousArt", json!(false)),
                ("manaValue", json!(0)),
            ] {
                x.insert(k.into(), v);
            }
        }
        m.insert("original".into(), original);
    } else if let (Some(printed), true) = (o.printed_def.as_ref().filter(|_| o.copied_def.is_some()), controlled) {
        // entered as a copy (Mockingbird): its card is the printed one
        let mut original = templates().get(&printed.name).cloned().unwrap_or_else(|| json!({"name": printed.name}));
        place_ids(&mut original, r, &format!("P{}", o.owner), &format!("P{}", o.controller), false);
        if let Value::Object(x) = &mut original {
            x.insert("id".into(), json!(r));
        }
        m.insert("original".into(), original);
    } else if controlled {
        let mut original = card_view(game, id, r, false, names, None);
        // (its card counts a characteristic-defining power too, as last counted before it entered: Java doesn't
        // count it again on the battlefield, and the others are as they were unless one came or went since)
        if let (Value::Object(x), true) = (&mut original, cda_counts_creatures(&o.def)) {
            let n = creatures_of(game, o.controller) - 1;
            set_pt(x, n);
        }
        m.insert("original".into(), original);
    }
    if let Some(printed) = o.printed_def.as_ref().filter(|_| o.copied_def.is_some() && !o.token) {
        // `PermanentImpl` copying another: a copy, its base power and toughness its card's
        m.insert("originalIsCopy".into(), json!(true));
        for (k, n) in [("originalPower", printed.power), ("originalToughness", printed.toughness)] {
            if let Some(Value::Object(x)) = m.get_mut(k) {
                x.insert("baseValue".into(), json!(n));
            }
        }
    }
    // a permanent whose card has another name gets that name too
    let original_name = m.get("original").and_then(|x| x.get("name")).cloned();
    if let Some(n) = original_name.filter(|n| Some(n) != m.get("name") && !m.contains_key("alternateName")) {
        m.insert("alternateName".into(), n);
    }
    m.insert("copy".into(), json!((o.token && o.token_image.is_none()) || (!o.token && o.copied_def.is_some())));
    m.insert(
        "nameOwner".into(),
        json!(if o.owner != o.controller { names.get(o.owner).copied().unwrap_or("") } else { "" }),
    );
    m.insert("nameController".into(), json!(names.get(o.controller).copied().unwrap_or("")));
    m.insert("controlled".into(), json!(controlled));
    for k in ["morphed", "disguised", "manifested", "cloaked"] {
        m.insert(k.into(), json!(false));
    }
    let to = game.attached(id);
    m.insert("attachedToPermanent".into(), json!(to.is_some()));
    m.insert("attachedControllerDiffers".into(), json!(to.is_some_and(|t| game.obj(t).controller != o.controller)));
    m.insert("mutateView".into(), json!({}));
    m.insert("mutated".into(), json!(!o.merged.is_empty()));
    if let Some(full) = o.printed_def.as_ref().filter(|f| f.room.len() == 2) {
        m.insert("roomLeftDoor".into(), json!(full.room[0].name));
        m.insert("roomRightDoor".into(), json!(full.room[1].name));
    }
    m.insert("roomLeftUnlocked".into(), json!(o.doors[0]));
    m.insert("roomRightUnlocked".into(), json!(o.doors[1]));
    m.insert("bandedCards".into(), json!([]));
    m.insert("controlledByOwner".into(), json!(o.owner == o.controller));
    v
}

/// Fields left out of the comparison, by name anywhere in the view: they can't match by design.
pub const IGNORED: &[(&str, &str)] = &[
    ("priorityTime", "the priority timer"),
    ("bufferTime", "the priority timer"),
    ("priorityTimeLeftSecs", "the priority timer"),
    ("priorityTimeSavedTimeMs", "the priority timer"),
    ("bufferTimeLeft", "the priority timer"),
    ("timerActive", "the priority timer"),
    ("totalErrorsCount", "Java's own error counters"),
    ("totalEffectsCount", "Java's own effect counters"),
    ("gameCycle", "Java's own state counter"),
    ("userData", "the player's settings, which the host passes through"),
    ("statesSavedSize", "Java's rollback states"),
    ("wins", "the match's score, which the host passes through"),
    ("winsNeeded", "the match's score, which the host passes through"),
    (
        "sideboard",
        "the deck's sideboard: the decision log doesn't place its cards (every id is `?`), and play doesn't change it",
    ),
    ("libraryCards", "added after the recorded Java views"),
    ("costChange", "added after the recorded Java views"),
    ("modifiedManaCostStr", "added after the recorded Java views"),
];

/// One field that differs: its path (`players[0].battlefield{B3}.tapped`), Java's value and the engine's.
#[derive(Clone, Debug, PartialEq)]
pub struct Difference {
    pub path: String,
    pub java: String,
    pub rust: String,
}

/// The path with list indexes and map keys left out (`players[].battlefield{}.tapped`), to count differences by field.
pub fn field_of(path: &str) -> String {
    let mut out = String::new();
    let mut skip: Option<char> = None;
    for c in path.chars() {
        match (skip, c) {
            (None, '[') => {
                skip = Some(']');
                out.push('[');
            }
            (None, '{') => {
                skip = Some('}');
                out.push('{');
            }
            (Some(end), c) if c == end => {
                skip = None;
                out.push(c);
            }
            (Some(_), _) => {}
            (None, c) => out.push(c),
        }
    }
    out
}

/// A map key that is an object's reference (`B3`, `H0.2`, `?`), not a field name.
fn is_ref(key: &str) -> bool {
    let mut c = key.chars();
    key == "?" || (c.next().is_some_and(|c| c.is_ascii_uppercase()) && c.next().is_some_and(|c| c.is_ascii_digit()))
}

fn ignored(key: &str) -> bool {
    IGNORED.iter().any(|(k, _)| *k == key)
}

fn short(v: Option<&Value>) -> String {
    match v {
        None => "(missing)".into(),
        Some(v) => {
            let s = v.to_string();
            if s.len() > 200 {
                format!("{}…", &s[..s.char_indices().nth(200).map(|(i, _)| i).unwrap_or(s.len())])
            } else {
                s
            }
        }
    }
}

/// An object's key in a list: its `id` when it has one.
fn list_key(v: &Value) -> Option<String> {
    v.get("id").and_then(|i| i.as_str()).map(|s| s.to_string())
}

/// Every field where the two views differ. Maps match by key; lists of objects with ids by id, other lists by place.
pub fn compare(java: &Value, rust: &Value) -> Vec<Difference> {
    let (mut java, mut rust) = (java.clone(), rust.clone());
    normalize_exiles(&mut java);
    normalize_exiles(&mut rust);
    let mut out = Vec::new();
    diff(&mut out, String::new(), Some(&java), Some(&rust));
    out
}

fn diff(out: &mut Vec<Difference>, path: String, java: Option<&Value>, rust: Option<&Value>) {
    // Gson leaves out nulls: a null is the same as a missing field
    let java = java.filter(|v| !v.is_null());
    let rust = rust.filter(|v| !v.is_null());
    match (java, rust) {
        (None, None) => {}
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            let mut keys: Vec<&String> = a.keys().collect();
            for k in b.keys() {
                if !a.contains_key(k) {
                    keys.push(k);
                }
            }
            for k in keys {
                if ignored(k) {
                    continue;
                }
                let p = if is_ref(k) {
                    format!("{}{{{}}}", path, k)
                } else if path.is_empty() {
                    k.clone()
                } else {
                    format!("{}.{}", path, k)
                };
                diff(out, p, a.get(k), b.get(k));
            }
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) => {
            let keyed = !a.is_empty() && a.iter().chain(b.iter()).all(|v| list_key(v).is_some());
            if keyed {
                let mut keys: Vec<String> = a.iter().filter_map(list_key).collect();
                for k in b.iter().filter_map(list_key) {
                    if !keys.contains(&k) {
                        keys.push(k);
                    }
                }
                for k in keys {
                    let x = a.iter().find(|v| list_key(v).as_deref() == Some(&k));
                    let y = b.iter().find(|v| list_key(v).as_deref() == Some(&k));
                    diff(out, format!("{}[{}]", path, k), x, y);
                }
            } else if a.len() != b.len() || a.iter().any(|v| v.is_object() || v.is_array()) {
                for i in 0..a.len().max(b.len()) {
                    diff(out, format!("{}[{}]", path, i), a.get(i), b.get(i));
                }
            } else if a != b {
                out.push(Difference { path, java: short(java), rust: short(rust) });
            }
        }
        (a, b) if a == b => {}
        (a, b) => out.push(Difference { path, java: short(a), rust: short(b) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_by_field() {
        let java = json!({"turn": 3, "players": [{"life": 20, "battlefield": {"B0": {"tapped": true}}}],
                          "priorityTime": 5, "stack": {}, "gone": null});
        let rust = json!({"turn": 3, "players": [{"life": 18, "battlefield": {"B0": {"tapped": false}}}],
                          "priorityTime": 9, "stack": {}});
        let d = compare(&java, &rust);
        let paths: Vec<&str> = d.iter().map(|x| x.path.as_str()).collect();
        assert_eq!(paths, vec!["players[0].life", "players[0].battlefield{B0}.tapped"]);
        assert_eq!(field_of("players[0].hand{H0.1}.rules[2]"), "players[].hand{}.rules[]");
    }

    #[test]
    fn lists_with_ids_match_by_id() {
        let java = json!({"combat": [{"id": "B1", "x": 1}, {"id": "B2", "x": 2}]});
        let rust = json!({"combat": [{"id": "B2", "x": 2}, {"id": "B1", "x": 1}]});
        assert!(compare(&java, &rust).is_empty());
    }

    /// A hosted game's deck printing shows in the card's views; a card without one keeps its template's
    #[test]
    fn a_cards_printing_shows_in_its_view() {
        let db = crate::cards();
        let mut game = crate::state::Game::new(2, 1);
        let a = game.create_obj(db.get("Forest").unwrap(), 0, crate::state::Zone::Hand);
        let b = game.create_obj(db.get("Forest").unwrap(), 0, crate::state::Zone::Hand);
        game.set_printing(a, "UNF:240:2");
        let va = cards_view(&game, &[a]);
        let vb = cards_view(&game, &[b]);
        let va = va.as_object().unwrap().values().next().unwrap();
        let vb = vb.as_object().unwrap().values().next().unwrap();
        assert_eq!((va["expansionSetCode"].as_str(), va["cardNumber"].as_str()), (Some("UNF"), Some("240")));
        assert_eq!(va["imageNumber"], 2);
        assert_ne!(vb["expansionSetCode"].as_str(), Some("UNF"));
    }

    #[test]
    fn library_cards_sent_only_for_viewer_and_keeps_hidden_face_down_cards() {
        let db = crate::cards();
        let mut game = crate::state::Game::new(2, 1);
        for name in ["Forest", "Forest", "Lightning Bolt"] {
            let id = game.create_obj(db.get(name).unwrap(), 0, crate::state::Zone::Library);
            game.player_mut(0).library.push(id);
        }
        // Face-down card exiled from player 0's library (non-foretell): must remain mixed in so it isn't leaked
        let hidden = game.create_obj(db.get("Mountain").unwrap(), 0, crate::state::Zone::Exile);
        game.obj_mut(hidden).face_down = true;
        std::sync::Arc::make_mut(&mut game.exile).push(hidden);
        // Opponent's library card must never appear in player 0's view
        let opp_card = game.create_obj(db.get("Island").unwrap(), 1, crate::state::Zone::Library);
        game.player_mut(1).library.push(opp_card);

        let att = AttachmentIndex::build(&game);
        let own = player_view(&game, 0, 0, &["A", "B"], &att, PassFlags::default());
        let opp = player_view(&game, 1, 0, &["A", "B"], &att, PassFlags::default());
        assert_eq!(own["libraryCount"], 3);
        assert_eq!(own["libraryCards"], json!({"Forest": 2, "Lightning Bolt": 1, "Mountain": 1}));
        assert!(opp.get("libraryCards").is_none());
    }

    /// Without its template a card's view is its name alone (no rules, types, P/T or printing): every verified card
    /// needs one, since only games of verified cards are played on Rust (cards that are only in the pool don't).
    /// Regenerate with `CardFactsTest` and `rust/tools/view_templates.py` (docs/rust/Views.md).
    #[test]
    fn every_verified_card_has_a_view_template() {
        let db = crate::cards();
        let mut missing: Vec<&str> = db
            .iter()
            .map(|c| c.name.as_str())
            .filter(|n| crate::is_verified(n))
            .filter(|n| !n.starts_with("token:") && !n.starts_with("emblem:"))
            .filter(|n| !super::templates().contains_key(*n))
            .collect();
        missing.sort();
        assert!(missing.is_empty(), "{} cards have no view template: {:?}", missing.len(), missing);
    }

    #[test]
    fn four_player_game_view_lists_players_in_clockwise_table_order() {
        let game = crate::state::Game::new(4, 1);
        let names = ["P0", "P1", "P2", "P3"];
        let v = game_view(&game, 0, &names);
        let ids: Vec<&str> = v["players"].as_array().unwrap().iter().map(|p| p["playerId"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["P0", "P3", "P2", "P1"]);
        // Mirror Mage.Web.Client boardModel.ts turnOrderAfter(players, meIndex)
        for me in 0..4 {
            let me_id = format!("P{me}");
            let me_idx = ids.iter().position(|id| *id == me_id).unwrap();
            let after: Vec<&str> = (1..4).map(|step| ids[(me_idx + 4 - step) % 4]).collect();
            let expected: Vec<String> = (1..4).map(|step| format!("P{}", (me + step) % 4)).collect();
            assert_eq!(after, expected.iter().map(String::as_str).collect::<Vec<_>>());
        }
    }

    #[test]
    fn commander_view_includes_cast_count_and_combat_damage_lines() {
        let db = crate::cards();
        let mut game = crate::state::Game::new(2, 1);
        game.commander_rules = crate::state::CommanderRules::from_game_type("Commander Two Player Duel");
        let cmdr = game.create_obj(db.get("Krenko, Mob Boss").unwrap(), 0, crate::state::Zone::Battlefield);
        game.obj_mut(cmdr).is_commander = true;
        game.player_mut(0).commanders.push(cmdr);
        game.player_mut(0).commander_casts.push((cmdr, 1));
        game.record_commander_damage(1, cmdr, 7);
        std::sync::Arc::make_mut(&mut game.battlefield).push(cmdr);

        let v = game_view(&game, 0, &["Alice", "Bob"]);
        let bf = v["players"][0]["battlefield"].as_object().unwrap();
        let rules = bf.values().next().unwrap()["rules"].as_array().unwrap();
        let texts: Vec<&str> = rules.iter().filter_map(Value::as_str).collect();
        assert!(texts.contains(&"<b>Commander</b> 1 time played from the command zone."), "got: {texts:?}");
        assert!(texts.contains(&"<b>Commander</b> did 7 combat damage to player Bob."), "got: {texts:?}");

        // Move to command zone and verify the same lines appear on commandList
        game.obj_mut(cmdr).zone = crate::state::Zone::Command;
        std::sync::Arc::make_mut(&mut game.battlefield).retain(|&id| id != cmdr);
        std::sync::Arc::make_mut(&mut game.command).push(cmdr);
        let v_cmd = game_view(&game, 0, &["Alice", "Bob"]);
        let cl = v_cmd["players"][0]["commandList"].as_array().unwrap();
        let cl_texts: Vec<&str> = cl[0]["rules"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(cl_texts.contains(&"<b>Commander</b> 1 time played from the command zone."), "got: {cl_texts:?}");
        assert!(cl_texts.contains(&"<b>Commander</b> did 7 combat damage to player Bob."), "got: {cl_texts:?}");
    }

    #[test]
    fn top_card_reveal_exposes_top_card_to_allowed_viewers() {
        let db = crate::cards();
        let mut game = Game::new(2, 1);
        let top = game.create_obj(db.get("Mountain").unwrap().clone(), 0, crate::state::Zone::Library);
        game.player_mut(0).library.push(top);

        // Without any reveal static, neither player sees topCard.
        let v0 = game_view(&game, 0, &["Alice", "Bob"]);
        let v1 = game_view(&game, 1, &["Alice", "Bob"]);
        assert!(v0["players"][0].get("topCard").is_none());
        assert!(v1["players"][0].get("topCard").is_none());

        // Conspicuous Snoop (PlayWithTheTopCardRevealedEffect): visible to both controller and opponent.
        let snoop = game.create_obj(db.get("Conspicuous Snoop").unwrap().clone(), 0, crate::state::Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(snoop);
        let v0 = game_view(&game, 0, &["Alice", "Bob"]);
        let v1 = game_view(&game, 1, &["Alice", "Bob"]);
        assert_eq!(v0["players"][0]["topCard"]["name"], "Mountain");
        assert_eq!(v1["players"][0]["topCard"]["name"], "Mountain");

        // Replace with Mystic Forge (LookAtTopCardOfLibraryAnyTimeEffect): visible only to controller.
        std::sync::Arc::make_mut(&mut game.battlefield).retain(|&id| id != snoop);
        let forge = game.create_obj(db.get("Mystic Forge").unwrap().clone(), 0, crate::state::Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(forge);
        let v0 = game_view(&game, 0, &["Alice", "Bob"]);
        let v1 = game_view(&game, 1, &["Alice", "Bob"]);
        assert_eq!(v0["players"][0]["topCard"]["name"], "Mountain");
        assert!(v1["players"][0].get("topCard").is_none());
    }

    #[test]
    fn partner_commanders_appear_in_can_play_objects_during_main1() {
        let db = crate::cards();
        let mut game = Game::new(2, 1);
        game.commander_rules = crate::state::CommanderRules::from_game_type("Commander Two Player Duel");
        game.starting_life = 40;
        game.turn = 1;
        game.active = Some(0);
        game.priority = Some(0);
        game.step = Some(crate::state::Step::PrecombatMain);
        let rograkh =
            game.create_obj(db.get("Rograkh, Son of Rohgahh").unwrap().clone(), 0, crate::state::Zone::Command);
        let ardenn =
            game.create_obj(db.get("Ardenn, Intrepid Archaeologist").unwrap().clone(), 0, crate::state::Zone::Command);
        game.register_commander(0, rograkh, false);
        game.register_commander(0, ardenn, false);
        let v = game_view(&game, 0, &["Alice", "Bob"]);
        let objs = v["canPlayObjects"]["objects"].as_object().expect("objects map");
        let rograkh_ref = crate::replay::reference(&game, rograkh);
        let entry = objs.get(&rograkh_ref).expect("Rograkh should be in canPlayObjects");
        assert!(!entry["basicCastAbilities"].as_array().unwrap().is_empty());
    }

    #[test]
    fn face_down_exiles_mask_hidden_cards_and_only_reveal_to_permitted_seats() {
        let db = crate::cards();
        let mut game = Game::new(2, 1);

        // Foretold card owned by seat 0: visible only to seat 0.
        let ft = game.create_obj(db.get("Lightning Bolt").unwrap().clone(), 0, crate::state::Zone::Exile);
        game.obj_mut(ft).foretold_turn = Some(1);
        std::sync::Arc::make_mut(&mut game.exile).push(ft);
        let ft_ref = crate::replay::reference(&game, ft);

        // Gonti-style exiled_face_down card owned by seat 0, playable by seat 1: visible only to seat 1.
        let gonti = game.create_obj(db.get("Grizzly Bears").unwrap().clone(), 0, crate::state::Zone::Exile);
        game.obj_mut(gonti).exiled_face_down = true;
        game.obj_mut(gonti).may_play = Some((1, u32::MAX));
        std::sync::Arc::make_mut(&mut game.exile).push(gonti);
        let gonti_ref = crate::replay::reference(&game, gonti);

        // Pure face-down exile owned by seat 0 with no may_play (Bomat Courier / Asmodeus): hidden from everyone.
        let secret = game.create_obj(db.get("Shock").unwrap().clone(), 0, crate::state::Zone::Exile);
        game.obj_mut(secret).exiled_face_down = true;
        std::sync::Arc::make_mut(&mut game.exile).push(secret);
        let secret_ref = crate::replay::reference(&game, secret);

        // Also cover o.face_down without exiled_face_down.
        let fd = game.create_obj(db.get("Opt").unwrap().clone(), 0, crate::state::Zone::Exile);
        game.obj_mut(fd).face_down = true;
        std::sync::Arc::make_mut(&mut game.exile).push(fd);
        let fd_ref = crate::replay::reference(&game, fd);

        let v0 = game_view(&game, 0, &["Alice", "Bob"]);
        let v1 = game_view(&game, 1, &["Alice", "Bob"]);

        // Seat 0 sees its own foretold card, but NOT Gonti's card or hidden cards.
        assert_eq!(v0["players"][0]["exile"][&ft_ref]["name"], "Foretell: Lightning Bolt");
        assert!(v0["players"][0]["exile"][&ft_ref]["secondCardFace"].is_object());
        assert_eq!(v0["players"][0]["exile"][&gonti_ref]["name"], "Face Down");
        assert_eq!(v0["players"][0]["exile"][&gonti_ref]["alternateName"], "Face Down");
        assert!(v0["players"][0]["exile"][&gonti_ref].get("secondCardFace").is_none());
        assert_eq!(v0["players"][0]["exile"][&gonti_ref]["faceDown"], true);
        assert_eq!(v0["players"][0]["exile"][&secret_ref]["name"], "Face Down");
        assert!(v0["players"][0]["exile"][&secret_ref].get("secondCardFace").is_none());
        assert_eq!(v0["players"][0]["exile"][&fd_ref]["name"], "Face Down");
        assert!(v0["players"][0]["exile"][&fd_ref].get("secondCardFace").is_none());

        // Seat 1 sees Gonti's card (in players[*].exile and exiles), but NOT seat 0's foretold or hidden cards.
        assert_eq!(v1["players"][0]["exile"][&ft_ref]["name"], "Foretell");
        assert!(v1["players"][0]["exile"][&ft_ref].get("secondCardFace").is_none());
        assert_eq!(v1["players"][0]["exile"][&gonti_ref]["name"], "Face Down: Grizzly Bears");
        assert!(v1["players"][0]["exile"][&gonti_ref]["secondCardFace"].is_object());
        assert_eq!(v1["players"][0]["exile"][&secret_ref]["name"], "Face Down");
        assert_eq!(v1["players"][0]["exile"][&fd_ref]["name"], "Face Down");
        assert!(v1["exiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|z| z.get(&gonti_ref).is_some_and(|c| c["name"] == "Face Down: Grizzly Bears")));
        assert!(v0["exiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|z| z.get(&gonti_ref).is_some_and(|c| c["name"] == "Face Down")));
    }

    #[test]
    fn manifested_and_cloaked_morph_flags_and_rules_hidden_from_opponents() {
        let db = crate::cards();
        let morph_def = db
            .iter()
            .find(|c| {
                c.abilities.iter().any(|a| matches!(a, crate::card::AbilityDef::MorphAbility { disguise: false, .. }))
            })
            .expect("db has a morph card")
            .clone();

        let mut game = Game::new(2, 1);
        let id = game.create_obj(morph_def.clone(), 0, crate::state::Zone::Battlefield);
        {
            let o = game.obj_mut(id);
            o.face_down = true;
            o.face_down_as = Some(crate::card::FaceDown::Manifest);
            o.face_up = Some(morph_def.clone());
            o.def = std::sync::Arc::new(morph_def.face_down(crate::card::FaceDown::Manifest));
        }
        std::sync::Arc::make_mut(&mut game.battlefield).push(id);
        let r = crate::replay::reference(&game, id);

        let own_view = game_view(&game, 0, &["Alice", "Bob"]);
        let opp_view = game_view(&game, 1, &["Alice", "Bob"]);
        let own_card = &own_view["players"][0]["battlefield"][&r];
        let opp_card = &opp_view["players"][0]["battlefield"][&r];

        assert_eq!(own_card["manifested"], true);
        assert_eq!(own_card["morphed"], true);
        assert!(own_card["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x.as_str().is_some_and(|s| s.contains("becomes a 2/2 face-down creature"))));

        assert_eq!(opp_card["manifested"], true);
        assert_eq!(opp_card["morphed"], false);
        assert_eq!(opp_card["disguised"], false);
        assert!(!opp_card["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x.as_str().is_some_and(|s| s.contains("becomes a 2/2 face-down creature"))));

        // A creature cast publicly with Morph still shows morphed: true and its Morph rule to opponents.
        let m_id = game.create_obj(morph_def.clone(), 0, crate::state::Zone::Battlefield);
        {
            let o = game.obj_mut(m_id);
            o.face_down = true;
            o.face_down_as = Some(crate::card::FaceDown::Morph);
            o.face_up = Some(morph_def.clone());
            o.def = std::sync::Arc::new(morph_def.face_down(crate::card::FaceDown::Morph));
        }
        std::sync::Arc::make_mut(&mut game.battlefield).push(m_id);
        let mr = crate::replay::reference(&game, m_id);
        let opp_morph = &game_view(&game, 1, &["Alice", "Bob"])["players"][0]["battlefield"][&mr];
        assert_eq!(opp_morph["morphed"], true);
        assert!(opp_morph["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x.as_str().is_some_and(|s| s.contains("becomes a 2/2 face-down creature"))));
    }

    #[test]
    fn mana_cost_to_symbols_canonical_order() {
        use crate::card::ManaCost;
        let complex = ManaCost::parse("{X}{2}{C}{S}{2/R}{C/W}{G/W}{G/W/P}{W}{B/P}").unwrap();
        assert_eq!(
            complex.to_symbols(),
            vec!["{X}", "{2}", "{C}", "{S}", "{2/R}", "{C/W}", "{G/W}", "{G/W/P}", "{W}", "{B/P}"]
        );
        let zero = ManaCost::parse("{0}").unwrap();
        assert_eq!(zero.to_symbols(), vec!["{0}"]);
        let unpayable = ManaCost { unpayable: true, ..ManaCost::default() };
        assert!(unpayable.to_symbols().is_empty());
        let mut copy = complex.clone();
        copy.text = "different text".into();
        assert!(complex.same_cost(&copy));
        copy.generic += 1;
        assert!(!complex.same_cost(&copy));
    }

    #[test]
    fn modified_mana_cost_emitted_for_tax_and_reductions() {
        let db = crate::cards();
        let mut game = Game::new(2, 1);
        game.commander_rules.enabled = true;

        // Commander in command zone with 1 prior cast (+2 generic tax)
        let cmdr_def = db.get("Grizzly Bears").unwrap().clone(); // {1}{G}
        let cmdr = game.create_obj(cmdr_def, 0, crate::state::Zone::Command);
        game.obj_mut(cmdr).is_commander = true;
        game.player_mut(0).commander_casts.push((cmdr, 1));
        std::sync::Arc::make_mut(&mut game.command).push(cmdr);
        let cmdr_ref = "C0";

        // Unmodified spell in hand should omit modifiedManaCostStr and costChange
        let plain_def = db.get("Lightning Bolt").unwrap().clone(); // {R}
        let plain = game.create_obj(plain_def, 0, crate::state::Zone::Hand);
        game.player_mut(0).hand.push(plain);
        let plain_ref = crate::replay::reference(&game, plain);

        // Spell in hand with cost reduction via Ruby Medallion ({R} or {1}{R} -> cheaper)
        let red_def = db.get("Hill Giant").unwrap().clone(); // {3}{R}
        let red_spell = game.create_obj(red_def, 0, crate::state::Zone::Hand);
        game.player_mut(0).hand.push(red_spell);
        let red_ref = crate::replay::reference(&game, red_spell);
        let medallion_def = db.get("Ruby Medallion").unwrap().clone();
        let medallion = game.create_obj(medallion_def, 0, crate::state::Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(medallion);

        // Spell in hand increased by Thalia, Guardian of Thraben
        let inst_def = db.get("Opt").unwrap().clone(); // {U}
        let inst = game.create_obj(inst_def, 0, crate::state::Zone::Hand);
        game.player_mut(0).hand.push(inst);
        let inst_ref = crate::replay::reference(&game, inst);
        let thalia_def = db.get("Thalia, Guardian of Thraben").unwrap().clone();
        let thalia = game.create_obj(thalia_def, 1, crate::state::Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(thalia);

        let v = game_view(&game, 0, &["Alice", "Bob"]);
        let cmdr_view = v["players"][0]["commandList"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == cmdr_ref)
            .expect("commander in commandList");
        assert_eq!(cmdr_view["modifiedManaCostStr"], json!(["{3}", "{G}"]));
        assert_eq!(cmdr_view["costChange"], "increased");

        // Ruby Medallion reduces Hill Giant {3}{R} by {1} -> {2}{R}
        let red_view = &v["myHand"][&red_ref];
        assert_eq!(red_view["modifiedManaCostStr"], json!(["{2}", "{R}"]));
        assert_eq!(red_view["costChange"], "reduced");

        // Thalia increases Opt {U} by {1} -> {1}{U}
        let inst_view = &v["myHand"][&inst_ref];
        assert_eq!(inst_view["modifiedManaCostStr"], json!(["{1}", "{U}"]));
        assert_eq!(inst_view["costChange"], "increased");

        // Thalia also increases Lightning Bolt {R} by {1} -> {1}{R} (and Ruby Medallion reduces it by {1} -> back to {R}!)
        let plain_view = &v["myHand"][&plain_ref];
        assert!(plain_view.get("modifiedManaCostStr").is_none());
        assert!(plain_view.get("costChange").is_none());
    }

    #[test]
    fn target_conditional_cost_reduction_does_not_preview_reduced_off_stack() {
        let db = crate::cards();
        let mut game = Game::new(2, 1);

        // Savage Stomp ({2}{G}, costs {2} less if it targets a Dinosaur you control) in hand.
        let stomp = game.create_obj(db.get("Savage Stomp").unwrap().clone(), 0, crate::state::Zone::Hand);
        game.player_mut(0).hand.push(stomp);
        let stomp_ref = crate::replay::reference(&game, stomp);

        // Player has Brindle Shoat (Boar) on battlefield and Drowsing Tyrannodon (Dinosaur) in hand only.
        let shoat = game.create_obj(db.get("Brindle Shoat").unwrap().clone(), 0, crate::state::Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(shoat);
        let dino = game.create_obj(db.get("Drowsing Tyrannodon").unwrap().clone(), 0, crate::state::Zone::Hand);
        game.player_mut(0).hand.push(dino);

        let v = game_view(&game, 0, &["Alice", "Bob"]);
        let stomp_view = &v["myHand"][&stomp_ref];
        assert!(
            stomp_view.get("modifiedManaCostStr").is_none(),
            "Savage Stomp must not preview reduced cost with Dinosaur only in hand: {stomp_view}"
        );
        assert!(stomp_view.get("costChange").is_none());

        // Even with a Dinosaur on the battlefield, target-conditional reduction must not preview before targeting.
        game.move_to(dino, crate::state::Zone::Battlefield);
        let stomp_ref2 = crate::replay::reference(&game, stomp);
        let v2 = game_view(&game, 0, &["Alice", "Bob"]);
        let stomp_view2 = &v2["myHand"][&stomp_ref2];
        assert!(
            stomp_view2.get("modifiedManaCostStr").is_none(),
            "Savage Stomp must not preview target-conditional discount before target selection: {stomp_view2}"
        );
        assert!(stomp_view2.get("costChange").is_none());

        // Unconditional green cost reduction (Emerald Medallion) still previews reduced cost {1}{G}.
        let medallion =
            game.create_obj(db.get("Emerald Medallion").unwrap().clone(), 0, crate::state::Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(medallion);
        let v3 = game_view(&game, 0, &["Alice", "Bob"]);
        let stomp_view3 = &v3["myHand"][&stomp_ref2];
        assert_eq!(stomp_view3["modifiedManaCostStr"], json!(["{1}", "{G}"]));
        assert_eq!(stomp_view3["costChange"], "reduced");
    }

    fn legacy_attached_to(game: &Game, host: ObjId) -> Vec<ObjId> {
        let mut attached: Vec<ObjId> =
            game.battlefield.iter().copied().filter(|a| game.attached(*a) == Some(host)).collect();
        attached.sort_by_key(|a| game.obj(*a).attached_at);
        attached
    }

    fn legacy_attached_to_player(game: &Game, seat: Seat) -> Vec<ObjId> {
        let mut attached: Vec<ObjId> =
            game.battlefield.iter().copied().filter(|a| game.attached_player(*a) == Some(seat)).collect();
        attached.sort_by_key(|a| game.obj(*a).attached_at);
        attached
    }

    fn assert_attachment_index_matches_legacy(game: &Game, viewer: Seat) {
        let idx = AttachmentIndex::build(game);
        let v = game_view(game, viewer, &["Alice", "Bob"]);
        let players = v["players"].as_array().expect("players array");
        for seat in 0..game.seats() {
            let p_view =
                players.iter().find(|p| p["playerId"] == format!("P{seat}")).expect("player present in game view");
            let expected_p: Vec<Value> =
                legacy_attached_to_player(game, seat).iter().map(|a| json!(reference(game, *a))).collect();
            assert_eq!(idx.attached_to_player(seat), legacy_attached_to_player(game, seat).as_slice());
            assert_eq!(p_view["attachments"], Value::Array(expected_p));
        }
        for id in game.all_permanents() {
            let expected = legacy_attached_to(game, id);
            assert_eq!(idx.attached_to(id), expected.as_slice());
            let r = reference(game, id);
            let perm = players
                .iter()
                .find_map(|p| p["battlefield"].get(&r))
                .expect("permanent present in a player battlefield");
            let expected_refs: Vec<Value> = expected.iter().map(|a| json!(reference(game, *a))).collect();
            assert_eq!(perm["attachments"], Value::Array(expected_refs));
            match game.attached(id) {
                Some(to) => {
                    assert_eq!(perm["attachedTo"], json!(reference(game, to)));
                    assert_eq!(perm["attachedToPermanent"], json!(true));
                    assert_eq!(
                        perm["attachedControllerDiffers"],
                        json!(game.obj(to).controller != game.obj(id).controller)
                    );
                }
                None => {
                    assert_eq!(perm["attachedToPermanent"], json!(false));
                    assert_eq!(perm["attachedControllerDiffers"], json!(false));
                    match game.attached_player(id) {
                        Some(seat) => assert_eq!(perm["attachedTo"], json!(format!("P{seat}"))),
                        None => assert!(perm.get("attachedTo").is_none()),
                    }
                }
            }
            // Verify restriction_hints matches standalone (unindexed) path identically.
            assert_eq!(restriction_hints(game, id, Some(&idx)), restriction_hints(game, id, None));
        }
    }

    fn spawn_bf(game: &mut Game, def: Arc<CardDef>, controller: Seat, token: bool) -> ObjId {
        let id = game.create_obj(def, controller, Zone::Battlefield);
        game.obj_mut(id).token = token;
        std::sync::Arc::make_mut(&mut game.battlefield).push(id);
        id
    }

    #[test]
    fn attachment_index_matches_legacy_across_scenarios() {
        let db = crate::cards();
        let mut game = Game::new(2, 1);
        game.step = Some(Step::PrecombatMain);
        let bears = db.get("Grizzly Bears").unwrap().clone();
        let plains = db.get("Plains").unwrap().clone();

        // 1. Unattached tokens yield empty attachments arrays and no attachedTo.
        let tok_a = spawn_bf(&mut game, bears.clone(), 0, true);
        let tok_b = spawn_bf(&mut game, bears.clone(), 1, true);
        assert_attachment_index_matches_legacy(&game, 0);

        // 2. Multiple attachments (Aura + Equipment + Fortification) on one host with ordering and tie-breaking.
        let host_a = spawn_bf(&mut game, bears.clone(), 0, false);
        let host_b = spawn_bf(&mut game, bears.clone(), 0, false);
        let land = spawn_bf(&mut game, plains, 0, false);
        let aura = spawn_bf(&mut game, db.get("Pacifism").unwrap().clone(), 1, false);
        let equip = spawn_bf(&mut game, db.get("Lightning Greaves").unwrap().clone(), 0, false);
        let mut fort_def = (*bears).clone();
        fort_def.name = "Test Fortification".into();
        fort_def.types = vec![CardType::Artifact];
        fort_def.subtypes = vec!["Fortification".into()];
        let fort = spawn_bf(&mut game, Arc::new(fort_def), 0, false);
        let aura_tie = spawn_bf(&mut game, db.get("Pacifism").unwrap().clone(), 1, false);

        let host_a_zcc = game.obj(host_a).zcc;
        let host_b_zcc = game.obj(host_b).zcc;
        let land_zcc = game.obj(land).zcc;
        game.attach_to(aura, host_a, host_a_zcc);
        game.attach_to(equip, host_a, host_a_zcc);
        game.attach_to(fort, land, land_zcc);
        game.attach_to(aura_tie, host_a, host_a_zcc);
        // Force an equal attached_at tie between aura and aura_tie after equip.
        game.obj_mut(aura).attached_at = 20;
        game.obj_mut(aura_tie).attached_at = 20;
        game.obj_mut(equip).attached_at = 10;
        assert_attachment_index_matches_legacy(&game, 0);
        assert_attachment_index_matches_legacy(&game, 1);

        // Verify exact ordering (equip first, then aura before aura_tie preserving battlefield order).
        let idx = AttachmentIndex::build(&game);
        assert_eq!(idx.attached_to(host_a), &[equip, aura, aura_tie]);
        assert_eq!(idx.attached_to(land), &[fort]);
        assert!(idx.attached_to(tok_a).is_empty());
        assert!(idx.attached_to(tok_b).is_empty());

        // Verify mixed controller placement + Pacifism CantAttackBlockAttachedEffect restriction icon/rules.
        let v0 = game_view(&game, 0, &["Alice", "Bob"]);
        let host_a_ref = reference(&game, host_a);
        let aura_ref = reference(&game, aura);
        let aura_view = &v0["players"][0]["battlefield"][&aura_ref];
        assert_eq!(aura_view["controlled"], json!(false));
        assert_eq!(aura_view["attachedControllerDiffers"], json!(true));
        let host_a_view = &v0["players"][0]["battlefield"][&host_a_ref];
        let icons = host_a_view["cardIcons"].as_array().expect("cardIcons array");
        assert!(icons.iter().any(|ic| ic["cardIconType"] == "OTHER_HAS_RESTRICTIONS"));

        // 3. Player-attached Auras (including ties).
        let curse_1 = spawn_bf(&mut game, db.get("Pacifism").unwrap().clone(), 0, false);
        let curse_2 = spawn_bf(&mut game, db.get("Pacifism").unwrap().clone(), 0, false);
        game.attach_to_player(curse_1, 1);
        game.attach_to_player(curse_2, 1);
        game.obj_mut(curse_1).attached_at = 50;
        game.obj_mut(curse_2).attached_at = 50;
        assert_attachment_index_matches_legacy(&game, 0);
        assert_eq!(AttachmentIndex::build(&game).attached_to_player(1), &[curse_1, curse_2]);

        // 4. Move attachment from host_a to host_b, then detach.
        game.attach_to(equip, host_b, host_b_zcc);
        assert_attachment_index_matches_legacy(&game, 0);
        assert_eq!(AttachmentIndex::build(&game).attached_to(host_b), &[equip]);
        game.unattach(equip);
        assert_attachment_index_matches_legacy(&game, 0);
        assert!(AttachmentIndex::build(&game).attached_to(host_b).is_empty());

        // 5. Remove an attachment and remove a host.
        game.move_to(aura_tie, Zone::Graveyard);
        assert_attachment_index_matches_legacy(&game, 0);
        game.move_to(land, Zone::Exile);
        assert_attachment_index_matches_legacy(&game, 0);

        // 6. Phasing out a host with an attached Aura leaves both in game.phased, not game.battlefield.
        assert!(game.phase_out(host_a, false));
        assert_attachment_index_matches_legacy(&game, 0);
        assert!(AttachmentIndex::build(&game).attached_to(host_a).is_empty());
    }

    #[test]
    #[ignore = "deterministic scaling benchmark for issue #680; run with --release -- --ignored --nocapture"]
    fn bench_attachment_view_scaling() {
        use std::hint::black_box;
        use std::time::Instant;

        let db = crate::cards();
        let token_def = db.get("Grizzly Bears").unwrap().clone();
        let aura_def = db.get("Pacifism").unwrap().clone();

        let make_board = |n: usize, with_attachments: bool| {
            let mut game = Game::new(2, 1);
            game.step = Some(Step::PrecombatMain);
            let mut ids = Vec::with_capacity(n);
            for i in 0..n {
                let seat = i % 2;
                let id = spawn_bf(&mut game, token_def.clone(), seat, true);
                ids.push(id);
            }
            if with_attachments {
                let attach_count = n / 8;
                for k in 0..attach_count {
                    let host = ids[k * 2];
                    let host_zcc = game.obj(host).zcc;
                    let aura = spawn_bf(&mut game, aura_def.clone(), (k + 1) % 2, false);
                    game.attach_to(aura, host, host_zcc);
                    if k % 4 == 0 {
                        let curse = spawn_bf(&mut game, aura_def.clone(), k % 2, false);
                        game.attach_to_player(curse, (k + 1) % 2);
                    }
                }
            }
            game
        };

        for (label, with_att) in [("unattached", false), ("mixed_attachments", true)] {
            println!("=== {} ===", label);
            let sizes: &[usize] = if with_att { &[64, 256, 512, 1024] } else { &[64, 256, 512, 1024, 4096] };
            for &n in sizes {
                let game = make_board(n, with_att);
                let bf = game.battlefield.clone();

                let iters_legacy = if n >= 4096 {
                    1
                } else if n >= 1024 {
                    2
                } else {
                    5
                };
                let t0 = Instant::now();
                let mut total_legacy = 0usize;
                for _ in 0..iters_legacy {
                    for &id in bf.iter() {
                        total_legacy += legacy_attached_to(&game, id).len();
                    }
                }
                let legacy_ms = t0.elapsed().as_secs_f64() * 1000.0 / iters_legacy as f64;
                black_box(total_legacy);

                let iters_idx = 20;
                let t1 = Instant::now();
                let mut total_idx = 0usize;
                for _ in 0..iters_idx {
                    let idx = AttachmentIndex::build(&game);
                    for &id in bf.iter() {
                        total_idx += idx.attached_to(id).len();
                    }
                }
                let idx_ms = t1.elapsed().as_secs_f64() * 1000.0 / iters_idx as f64;
                black_box(total_idx);

                let view_ms = if n <= 1024 {
                    let iters_view = if n >= 1024 { 2 } else { 5 };
                    let tv = Instant::now();
                    for _ in 0..iters_view {
                        black_box(game_view(&game, 0, &["Alice", "Bob"]));
                    }
                    format!("{:.2} ms", tv.elapsed().as_secs_f64() * 1000.0 / iters_view as f64)
                } else {
                    "skipped".to_string()
                };

                println!(
                    "N={:4} (bf={:4}): legacy_lookup={:7.2} ms | index_lookup={:6.3} ms ({:6.1}x) | game_view={}",
                    n,
                    bf.len(),
                    legacy_ms,
                    idx_ms,
                    legacy_ms / idx_ms.max(0.0001),
                    view_ms
                );
            }
        }
    }

    #[test]
    fn command_view_marks_mode_banners_and_player_view_emits_thg_team_fields() {
        let db = crate::cards();
        let anthem = db.get("Glorious Anthem").expect("Glorious Anthem");

        // 1. Archenemy banner marked as MODE_BANNER, while real EmblemOfCard is not.
        let mut ag = Game::new(4, 5);
        crate::career::apply_archenemy(
            &mut ag,
            0,
            &crate::career::ArchenemySpec {
                name: Some("Hunt the Dread Tyrant".into()),
                player_is_archenemy: false,
                archenemy_life: 60,
                challenger_life: 20,
                schemes: vec![crate::career::SchemeSpec {
                    name: "All Shall Smolder".into(),
                    text: "Deal 3 damage.".into(),
                    damage_opponents: 3,
                    ..Default::default()
                }],
            },
        );
        crate::career::emblem_of_card(&mut ag, 1, &anthem);
        let av = game_view(&ag, 0, &["Hero", "The Dread Tyrant", "Ally1", "Ally2"]);
        let by_name = |v: &Value, name: &str| {
            v["players"].as_array().unwrap().iter().find(|p| p["name"] == name).expect("player present").clone()
        };
        let boss = by_name(&av, "The Dread Tyrant");
        let boss_cmd = boss["commandList"].as_array().unwrap();
        assert_eq!(boss_cmd[0]["name"], "Hunt the Dread Tyrant");
        assert_eq!(boss_cmd[0]["mageObjectType"], "MODE_BANNER");
        assert_eq!(boss_cmd[0]["isModeBanner"], true);
        assert_eq!(boss_cmd[0]["cardNumber"], "");
        assert_eq!(boss_cmd[1]["name"], "Glorious Anthem");
        assert!(boss_cmd[1].get("isModeBanner").is_none());
        // Non-team games omit team/isAlly
        let hero_ae = by_name(&av, "Hero");
        assert!(hero_ae.get("team").is_none());
        assert!(hero_ae.get("isAlly").is_none());

        // 2. THG banner marked as MODE_BANNER, and PlayerView emits team + isAlly.
        let mut tg = Game::new(4, 7);
        let names = vec!["Hero".into(), "Boros Vanguard".into(), "Foe1".into(), "Foe2".into()];
        crate::career::apply_thg(
            &mut tg,
            0,
            &names,
            &crate::career::ThgSpec {
                name: Some("The Guild Clash".into()),
                partner_name: Some("Boros Vanguard".into()),
                team_life: 30,
                commander: false,
            },
        );
        let tv = game_view(&tg, 0, &["Hero", "Boros Vanguard", "Foe1", "Foe2"]);
        let hero = by_name(&tv, "Hero");
        let partner = by_name(&tv, "Boros Vanguard");
        let foe1 = by_name(&tv, "Foe1");
        let foe2 = by_name(&tv, "Foe2");
        let human_cmd = hero["commandList"].as_array().unwrap();
        assert_eq!(human_cmd[0]["name"], "Two-Headed Giant (Boros Vanguard)");
        assert_eq!(human_cmd[0]["mageObjectType"], "MODE_BANNER");
        assert_eq!(human_cmd[0]["isModeBanner"], true);
        assert_eq!(hero["team"], 0);
        assert_eq!(hero["isAlly"], false);
        assert_eq!(partner["team"], 0);
        assert_eq!(partner["isAlly"], true);
        assert_eq!(foe1["team"], 1);
        assert_eq!(foe1["isAlly"], false);
        assert_eq!(foe2["team"], 1);
        assert_eq!(foe2["isAlly"], false);
    }

    #[test]
    fn game_view_with_passes_populates_live_passed_flags_by_seat() {
        let game = Game::new(4, 1);
        let names = ["P0", "P1", "P2", "P3"];
        let passes = [
            PassFlags { passed_turn: true, passed_until_end_of_turn: true, ..Default::default() },
            PassFlags { passed_until_next_main: true, passed_until_stack_resolved: true, ..Default::default() },
            PassFlags { passed_all_turns: true, ..Default::default() },
            PassFlags { passed_until_end_step_before_my_turn: true, ..Default::default() },
        ];
        let v = game_view_with_passes(&game, 0, &names, &passes);
        let by_id =
            |id: &str| v["players"].as_array().unwrap().iter().find(|p| p["playerId"] == id).expect("player present");

        let p0 = by_id("P0");
        assert_eq!(p0["passedTurn"], true);
        assert_eq!(p0["passedUntilEndOfTurn"], true);
        assert_eq!(p0["passedUntilNextMain"], false);
        assert_eq!(p0["passedUntilStackResolved"], false);
        assert_eq!(p0["passedAllTurns"], false);
        assert_eq!(p0["passedUntilEndStepBeforeMyTurn"], false);

        let p1 = by_id("P1");
        assert_eq!(p1["passedTurn"], false);
        assert_eq!(p1["passedUntilNextMain"], true);
        assert_eq!(p1["passedUntilStackResolved"], true);

        let p2 = by_id("P2");
        assert_eq!(p2["passedAllTurns"], true);
        assert_eq!(p2["passedTurn"], false);

        let p3 = by_id("P3");
        assert_eq!(p3["passedUntilEndStepBeforeMyTurn"], true);
        assert_eq!(p3["passedAllTurns"], false);

        // Plain `game_view` still defaults every flag to false.
        let plain = game_view(&game, 0, &names);
        for p in plain["players"].as_array().unwrap() {
            assert_eq!(p["passedTurn"], false);
            assert_eq!(p["passedUntilEndOfTurn"], false);
            assert_eq!(p["passedUntilNextMain"], false);
            assert_eq!(p["passedUntilStackResolved"], false);
            assert_eq!(p["passedAllTurns"], false);
            assert_eq!(p["passedUntilEndStepBeforeMyTurn"], false);
        }
    }
}
