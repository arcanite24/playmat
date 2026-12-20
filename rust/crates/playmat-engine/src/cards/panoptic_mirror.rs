//! Panoptic Mirror: "Imprint - {X}, {T}: You may exile an instant or sorcery card with mana value X from your hand.
//! At the beginning of your upkeep, you may copy a card exiled with Panoptic Mirror. If you do, you may cast the copy
//! without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PanopticMirror.PanopticMirrorExileEffect", imprint),
    Handler::effect("PanopticMirror.PanopticMirrorCastEffect", copy_and_cast),
];

/// Optionally exiles an instant or sorcery card with mana value X from the controller's hand and imprints it on
/// Panoptic Mirror.
fn imprint(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let count = cx.item.x;
    let hand = game.player(you).hand.clone();
    let eligible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| {
            (game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
                && game.obj(c).def.mana_value() as i32 == count
        })
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    let prompt = format!("Exile a instant or sorcery card with mana value equal to {count} from your hand?");
    if !choose_use(game, d, you, &prompt)? {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &eligible, 1, 1, &item_rule(game, cx.item))?.first().copied();
    let Some(card) = chosen else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && cx.source_on_battlefield(game) {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}

/// Copies an imprinted card still in exile and optionally casts the copy without paying its mana cost.
fn copy_and_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let imprinted: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter_map(|&(s, z, c)| {
            if s == src && z == zcc && game.obj(c).zone == Zone::Exile {
                Some(c)
            } else {
                None
            }
        })
        .collect();
    if imprinted.is_empty() {
        return Some(());
    }
    let chosen = if imprinted.len() == 1 {
        imprinted[0]
    } else {
        let Some(c) = choose_cards(game, d, you, &imprinted, &imprinted, 1, 1, "card to copy")?.first().copied()
        else {
            return Some(());
        };
        c
    };
    let def = game.obj(chosen).def.clone();
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    if choose_use(game, d, you, "Cast the copied card without paying mana cost?")? {
        cast_free_face(game, d, you, copy);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
