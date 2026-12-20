//! Tajuru Paragon: "Tajuru Paragon is also a Cleric, Rogue, Warrior, and Wizard. Kicker {3}. When Tajuru Paragon
//! enters, if it was kicked, reveal the top six cards of your library. You may put a card that shares a creature
//! type with it from among them into your hand. Put the rest on the bottom of your library in a random order."
//! (`HasSubtypesSourceEffect` is already registered in `has_subtypes_source_effect.rs`.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TajuruParagon.TajuruParagonEffect", apply)];

/// Reveals the top six cards of your library, optionally puts one sharing a creature type with the source (or its
/// LKI) into your hand, and puts the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(6).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let src_zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: src_zcc,
        paren: false,
        cards: top.iter().map(|c| (*c, Zone::Library)).collect(),
    });

    let possible: Vec<ObjId> =
        top.iter().copied().filter(|c| shares_creature_type(game, cx.source_id(), cx.source.1, *c)).collect();
    let mut picked: Option<ObjId> = None;
    if !possible.is_empty() {
        let src_name = game.obj(cx.source_id()).name().to_string();
        let prompt = format!("card that shares a creature type with {src_name}");
        picked = choose_cards(game, d, you, &top, &possible, 0, 1, &prompt)?.first().copied();
        if let Some(card) = picked {
            game.move_to(card, Zone::Hand);
        }
    }

    let mut rest: Vec<ObjId> =
        top.into_iter().filter(|c| Some(*c) != picked && game.obj(*c).zone == Zone::Library).collect();
    if !rest.is_empty() {
        game.player_mut(you).library.retain(|c| !rest.contains(c));
        game.rng.shuffle(&mut rest);
        game.player_mut(you).library.extend(rest);
    }
    Some(())
}

/// Checks whether `card` shares a creature subtype with `source` (using LKI if `source` left the battlefield).
fn shares_creature_type(game: &Game, source: ObjId, source_zcc: u32, card: ObjId) -> bool {
    let src = game.obj(source);
    let on_bf = src.zone == Zone::Battlefield && src.zcc == source_zcc;
    let src_def = if on_bf { &src.def } else { src.lki_def.as_deref().unwrap_or(&src.def) };
    let card_def = &game.obj(card).def;

    let is_creature_sub = |s: &str| !crate::card::NON_CREATURE_TYPES.contains(&s);
    if card_def.all_creature_types {
        if src_def.all_creature_types || src_def.subtypes.iter().any(|s| is_creature_sub(s)) {
            return true;
        }
        return on_bf && ["Cleric", "Rogue", "Warrior", "Wizard"].iter().any(|s| game.has_subtype(source, s));
    }
    if src_def.all_creature_types {
        return card_def.subtypes.iter().any(|s| is_creature_sub(s));
    }
    card_def.subtypes.iter().filter(|s| is_creature_sub(s.as_str())).any(|s| {
        if on_bf {
            game.has_subtype(source, s)
        } else {
            src_def.subtypes.iter().any(|t| t == s) || has_subtype(game, source, s)
        }
    })
}
