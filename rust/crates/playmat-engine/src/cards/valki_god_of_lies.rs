//! Valki, God of Lies // Tibalt, Cosmic Impostor:
//! - Valki ETB: "When Valki enters, each opponent reveals their hand. For each opponent, exile a creature card they
//!   revealed this way until Valki leaves the battlefield."
//! - Valki {X}: "Choose a creature card exiled with Valki with mana value X. Valki becomes a copy of that card."
//! - Tibalt +2 / -3 / -8: exile cards into Tibalt's exile zone and add {R}{R}{R}.

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ValkiGodOfLies.ValkiGodOfLiesRevealExileEffect", apply),
    Handler::effect("ValkiGodOfLies.ValkiGodOfLiesCopyExiledEffect", copy_exiled),
    Handler::effect("ValkiGodOfLies.ExileTopCardEachPlayersLibrary", exile_top_each),
    Handler::effect("ValkiGodOfLies.ExileTargetArtifactOrCreatureEffect", exile_target_perm),
    Handler::effect("ValkiGodOfLies.ExileAllCardsFromAllGraveyards", exile_all_graveyards),
    Handler::as_though(
        "TibaltCosmicImpostorEmblem.TibaltCosmicImpostorPlayFromExileEffect",
        AsThough::Play(play_from_tibalt),
    ),
];

fn play_from_tibalt(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let (src, zcc) = game.obj(id).exiled_with?;
    let exiled_by_tibalt = game
        .exiled_for_source
        .iter()
        .any(|&(s, z, c)| s == src && z == zcc && c == id)
        && matches!(
            game.obj(src).def.name.as_str(),
            "Valki, God of Lies" | "Tibalt, Cosmic Impostor"
        )
        && game.obj(src).owner == cx.controller;
    exiled_by_tibalt.then(PlayWay::default)
}

/// Each opponent reveals their hand; for each non-empty hand, the controller chooses a creature card to exile until
/// Valki leaves the battlefield (returning to its owner's hand when Valki leaves).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let rule = item_rule(game, cx.item);
    let mut cards_to_exile = Vec::new();
    for opp in game.opponents_of(you) {
        let hand = game.player(opp).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let look = crate::state::LookedAt {
            viewer: you,
            source: src,
            zcc: game.obj(src).zcc,
            bare: false,
            cards: hand.clone(),
        };
        game.looked_at.push(look);
        let possible: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
        let chosen = choose_cards(game, d, you, &hand, &possible, 1, 1, &rule)?;
        if cx.source_on_battlefield(game) {
            cards_to_exile.extend(chosen);
        }
    }
    for c in cards_to_exile {
        if game.obj(c).zone == Zone::Hand {
            game.move_to(c, Zone::Exile);
            game.exiled_until_leaves.push((src, zcc, c));
            game.return_to_hand.push(c);
        }
    }
    Some(())
}

fn copy_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let want_mv = cx.item.x.max(0) as u32;
    let candidates: Vec<ObjId> = game
        .exiled_until_leaves
        .iter()
        .filter(|&&(s, z, c)| {
            s == src
                && z == zcc
                && game.obj(c).zone == Zone::Exile
                && game.has_type(c, CardType::Creature)
                && game.obj(c).def.mana_value() == want_mv
        })
        .map(|&(_, _, c)| c)
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, "creature card exiled with Valki")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let copy_def = game.obj(card).def.clone();
    let o = game.obj_mut(src);
    o.copied_def = Some(copy_def);
    Some(())
}

fn exile_top_each(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    for offset in 0..game.seats() {
        let p = (you + offset) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(&top) = game.player(p).library.first() {
            game.move_to(top, Zone::Exile);
            if game.obj(top).zone == Zone::Exile {
                game.obj_mut(top).exiled_with = Some((src, zcc));
                game.obj_mut(top).any_mana = true;
                game.exiled_for_source.push((src, zcc, top));
            }
        }
    }
    Some(())
}

fn exile_target_perm(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile {
        game.obj_mut(target).exiled_with = Some((src, zcc));
        game.obj_mut(target).any_mana = true;
        game.exiled_for_source.push((src, zcc, target));
    }
    Some(())
}

fn exile_all_graveyards(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut cards = Vec::new();
    for offset in 0..game.seats() {
        let p = (you + offset) % game.seats();
        if !game.player(p).lost {
            cards.extend(game.player(p).graveyard.iter().copied());
        }
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some((src, zcc));
            game.obj_mut(c).any_mana = true;
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    let snow = game.is_snow(src);
    game.player_mut(you).add_pool_mana(Mana::of(Color::R, 3), snow, false);
    Some(())
}
