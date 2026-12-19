//! Aminatou's Augury: "Exile the top eight cards of your library. You may put a land card from among them onto the
//! battlefield. Until end of turn, for each nonland card type, you may cast a spell of that type from among the
//! exiled cards without paying its mana cost."

use super::*;
use crate::state::ResolvedStatic;

const CAST_HANDLER: &str = "AminatousAugury.AminatousAuguryCastFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AminatousAugury.AminatousAuguryEffect", apply),
    Handler::as_though(
        "AminatousAugury.AminatousAuguryCastFromExileEffect",
        AsThough::PlayThen(may_cast, record_cast),
    ),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().copied().take(8).collect();
    let mut exiled = Vec::new();
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }

    let lands: Vec<ObjId> = exiled.iter().copied().filter(|&c| game.obj(c).is(CardType::Land)).collect();
    if !lands.is_empty()
        && choose_use(game, d, you, "Put a land from among the exiled cards into play?")?
    {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, you, &exiled, &lands, 1, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            exiled.retain(|&c| c != card);
            enter_battlefield(game, d, card, you, false);
        }
    }

    let targets: Vec<(Target, u32)> = exiled
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Exile && !game.obj(c).def.is(CardType::Land))
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    if targets.is_empty() {
        return Some(());
    }

    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardStatic",
        "handler": CAST_HANDLER,
    })) else {
        return Some(());
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets,
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn may_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile || face.is(CardType::Land) {
        return None;
    }
    let zcc = game.obj(id).zcc;
    if !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc) {
        return None;
    }
    let mut roles: Vec<u16> = cx.args.iter().filter_map(|s| s.parse::<u16>().ok()).collect();
    roles.push(types_mask(&face.types));
    if !can_assign_distinct_types(&roles) {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}

fn record_cast(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let spell_zcc = game.obj(spell).zcc;
    let mask = types_mask(&game.obj(spell).def.types);
    for r in &mut game.card_statics {
        if r.source != source
            || r.controller != controller
            || !r.targets.iter().any(|(t, z)| *t == Target::Obj(spell) && *z + 1 == spell_zcc)
        {
            continue;
        }
        if let EffectDef::CardStatic { handler, args, .. } = &mut r.effect {
            if handler.java() == CAST_HANDLER {
                args.push(mask.to_string());
                break;
            }
        }
    }
    Some(())
}

fn types_mask(types: &[CardType]) -> u16 {
    let mut mask = 0u16;
    for t in types {
        let bit = match t {
            CardType::Artifact => 0,
            CardType::Battle => 1,
            CardType::Creature => 2,
            CardType::Enchantment => 3,
            CardType::Instant => 4,
            CardType::Kindred => 5,
            CardType::Planeswalker => 6,
            CardType::Sorcery => 7,
            CardType::Land => continue,
        };
        mask |= 1u16 << bit;
    }
    mask
}

fn can_assign_distinct_types(roles: &[u16]) -> bool {
    if roles.len() > 8 {
        return false;
    }
    let mut matched = [None::<usize>; 8];
    for (i, _) in roles.iter().enumerate() {
        let mut seen = [false; 8];
        if !augment(i, roles, &mut matched, &mut seen) {
            return false;
        }
    }
    true
}

fn augment(card: usize, roles: &[u16], matched: &mut [Option<usize>; 8], seen: &mut [bool; 8]) -> bool {
    let mask = roles[card];
    for bit in 0..8 {
        if (mask & (1u16 << bit)) == 0 || seen[bit] {
            continue;
        }
        seen[bit] = true;
        let can_take = match matched[bit] {
            None => true,
            Some(other) => augment(other, roles, matched, seen),
        };
        if can_take {
            matched[bit] = Some(card);
            return true;
        }
    }
    false
}
