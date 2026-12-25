//! Kotose, the Silent Spider: "When Kotose, the Silent Spider enters, exile target card other than a basic land card
//! from an opponent's graveyard. Search that player's graveyard, hand, and library for any number of cards with the same
//! name as that card and exile them. Then that player shuffles. For as long as you control Kotose, you may play one of
//! the exiled cards, and you may spend mana as though it were mana of any color to cast it."

use super::*;
use crate::state::ResolvedStatic;

const PLAY_HANDLER: &str = "KotoseTheSilentSpider.KotoseTheSilentSpiderPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KotoseTheSilentSpider.KotoseTheSilentSpiderEffect", apply),
    Handler::as_though("KotoseTheSilentSpider.KotoseTheSilentSpiderPlayEffect", AsThough::PlayThen(can_play, cast_one))
        .lasting(),
];

/// Exiles the targeted card from the opponent's graveyard, searches their graveyard, hand, and library for any number
/// of cards with the same name and exiles them, shuffles their library, and installs a lasting permission letting you
/// play one of those exiled cards (spending mana as though of any color) for as long as you control this permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    let opponent = game.obj(card).owner;
    if opponent == you {
        return Some(());
    }
    let card_name = game.obj(card).name().to_string();
    let (src, src_zcc) = cx.source;

    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.exiled_for_source.push((src, src_zcc, card));
    }

    let mut to_exile: Vec<ObjId> = Vec::new();
    let named = |game: &Game, zone: &[ObjId]| -> Vec<ObjId> {
        if card_name.is_empty() {
            return Vec::new();
        }
        zone.iter().copied().filter(|c| game.obj(*c).name() == card_name).collect()
    };

    let choose_or_empty = |game: &mut Game,
                           d: &mut dyn Decider,
                           shown: &[ObjId],
                           matched: &[ObjId],
                           prompt: &str|
     -> Option<Vec<ObjId>> {
        if shown.is_empty() {
            return Some(Vec::new());
        }
        if !matched.is_empty() {
            return choose_cards(game, d, you, shown, matched, 0, matched.len(), prompt);
        }
        loop {
            match ask(game, d, you, &Query::Cards { objs: Vec::new(), required: false }) {
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => return Some(Vec::new()),
            }
            if d.stopped() {
                return None;
            }
        }
    };

    // Graveyard
    let grave = game.player(opponent).graveyard.clone();
    let gy_match = named(game, &grave);
    let prompt = format!("cards named {card_name} from {}'s graveyard", log::player(opponent));
    let chosen = choose_or_empty(game, d, &grave, &gy_match, &prompt)?;
    to_exile.extend(chosen);

    // Hand
    let hand = game.player(opponent).hand.clone();
    let hand_match = named(game, &hand);
    let prompt = format!("cards named {card_name} from {}'s hand", log::player(opponent));
    let chosen = choose_or_empty(game, d, &hand, &hand_match, &prompt)?;
    to_exile.extend(chosen);

    // Library (respecting search restrictions and limits)
    if !cards::cant_search_library(game, you, opponent, src) {
        let mut shown = game.player(opponent).library.clone();
        if let Some(limit) = cards::search_limit(game, you, opponent) {
            shown.truncate(limit);
        }
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let lib_match = named(game, &shown);
        game.searching = Some((shown.clone(), Vec::new()));
        let prompt = format!("cards named {card_name} from {}'s library", log::player(opponent));
        let chosen = choose_or_empty(game, d, &shown, &lib_match, &prompt);
        game.searching = None;
        to_exile.extend(chosen?);
    }

    for &c in &to_exile {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.exiled_for_source.push((src, src_zcc, c));
        }
    }

    let mut library = game.player(opponent).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opponent).library = library;

    let mut exiled: Vec<ObjId> = to_exile;
    exiled.push(card);
    exiled.retain(|c| game.obj(*c).zone == Zone::Exile);
    if exiled.is_empty() || !cx.source_on_battlefield(game) {
        return Some(());
    }

    // First entry tracks this exact permanent so leaving the battlefield or blinking ends permission.
    let mut targets: Vec<(Target, u32)> = Vec::with_capacity(exiled.len() + 1);
    targets.push((Target::Obj(src), src_zcc));
    for c in exiled {
        game.obj_mut(c).any_mana = true;
        targets.push((Target::Obj(c), game.obj(c).zcc));
    }

    let handler: StaticHandler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let r = ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp: game.timestamp(),
        targets,
        until_turn_of: None,
        lasting: true,
    };
    game.card_statics.push(r);
    Some(())
}

/// Permits playing one exiled card from this batch while you still control this exact Kotose permanent.
fn can_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if seat != cx.controller || o.zone != Zone::Exile {
        return None;
    }
    let src = cx.target_obj(game, 0)?;
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).controller != seat {
        return None;
    }
    if !cx.targets.iter().skip(1).any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc) {
        return None;
    }
    Some(PlayWay::default())
}

/// Once one spell from this batch is cast through this permission, clear the batch and remove `any_mana` from any
/// sibling cards that are not still covered by another active Kotose permission.
fn cast_one(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let zcc = game.obj(spell).zcc;
    let cleared: Vec<(ObjId, u32)> = {
        let Some(r) = game.card_statics.iter_mut().find(|r| {
            r.source == source
                && r.controller == controller
                && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER)
                && r.targets.iter().skip(1).any(|(t, z)| *t == Target::Obj(spell) && (*z == zcc || *z + 1 == zcc))
        }) else {
            return Some(());
        };
        let rest: Vec<(ObjId, u32)> = r
            .targets
            .iter()
            .skip(1)
            .filter_map(|(t, z)| match t {
                Target::Obj(c) if *c != spell => Some((*c, *z)),
                _ => None,
            })
            .collect();
        r.targets.clear();
        rest
    };

    for (c, czcc) in cleared {
        let still_covered = game.card_statics.iter().any(|r| {
            matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER)
                && r.targets.iter().skip(1).any(|(t, z)| *t == Target::Obj(c) && *z == czcc)
        });
        if !still_covered && game.obj(c).zone == Zone::Exile && game.obj(c).zcc == czcc {
            game.obj_mut(c).any_mana = false;
        }
    }
    Some(())
}
