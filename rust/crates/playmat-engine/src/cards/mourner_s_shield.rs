//! Mourner's Shield: "Imprint - When Mourner's Shield enters the battlefield, you may exile target card from a
//! graveyard. {2}, {T}: Prevent all damage that would be dealt this turn by a source of your choice that shares a
//! color with the exiled card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MournersShield.MournersShieldImprintEffect", imprint),
    Handler::replacement(
        "MournersShield.MournersShieldEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        replace,
    )
    .on_start(choose_matching_source),
];

/// Exiles the target card from a graveyard into this permanent's exile zone and imprints it.
fn imprint(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        if cx.source_on_battlefield(game) {
            let name = game.obj(card).name().to_string();
            game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
        }
    }
    Some(())
}

fn choose_matching_source(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let src_zcc = game.obj(cx.source).zcc;
    let mut imprinted_colors: Vec<Color> = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == cx.source && z == src_zcc && game.obj(c).zone == Zone::Exile {
            for col in game.colors(c) {
                if !imprinted_colors.contains(&col) {
                    imprinted_colors.push(col);
                }
            }
        }
    }
    if imprinted_colors.is_empty() {
        return Some(Vec::new());
    }
    let mut can: Vec<ObjId> = game.stack.iter().filter(|i| i.ability.is_none()).map(|i| i.card).collect();
    can.extend(game.battlefield.iter().copied());
    for p in 0..game.seats() {
        can.extend(game.player(p).graveyard.iter().copied());
    }
    can.extend(game.exile.iter().copied());
    can.dedup();
    can.retain(|&id| game.colors(id).iter().any(|c| imprinted_colors.contains(c)));
    if can.is_empty() {
        return Some(Vec::new());
    }
    let chosen = choose_cards(game, d, cx.controller, &can, &can, 1, 1, "source of your choice")?;
    Some(chosen.into_iter().map(|o| (Target::Obj(o), game.obj(o).zcc)).collect())
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.source.is_some() && cx.target_obj(game, 0) == ev.source
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
