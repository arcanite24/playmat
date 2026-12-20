//! Chrome Mox: "Imprint - When Chrome Mox enters the battlefield, you may exile a nonartifact, nonland card from
//! your hand. {T}: Add one mana of any of the exiled card's colors."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChromeMox.ChromeMoxEffect", imprint),
    Handler::mana("ChromeMox.ChromeMoxManaEffect", net_mana, produce_mana),
];

/// Exiles a chosen nonartifact, nonland card from the controller's hand and imprints it on this permanent.
fn imprint(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let hand = game.player(you).hand.clone();
    let eligible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| !game.has_type(c, CardType::Land) && !game.has_type(c, CardType::Artifact))
        .collect();
    let chosen = if !hand.is_empty() && !eligible.is_empty() {
        choose_cards(game, d, you, &hand, &eligible, 1, 1, &item_rule(game, cx.item))?.first().copied()
    } else {
        None
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if let Some(card) = chosen {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, card));
            let name = game.obj(card).name().to_string();
            game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
        }
    } else {
        game.obj_mut(src).add_info("imprint", "[Imprinted card - None]");
    }
    Some(())
}

/// Colors of the first card currently imprinted on this permanent.
fn imprinted_colors(game: &Game, source: ObjId) -> Vec<Color> {
    let zcc = game.obj(source).zcc;
    let Some((_, _, card)) = game
        .exiled_for_source
        .iter()
        .find(|&&(s, z, c)| s == source && z == zcc && game.obj(c).zone == Zone::Exile)
    else {
        return Vec::new();
    };
    let cs = game.colors(*card);
    Color::ALL.into_iter().filter(|c| cs.contains(c)).collect()
}

fn net_mana(game: &Game, cx: &ManaCx) -> Mana {
    let mut m = Mana::default();
    for c in imprinted_colors(game, cx.source) {
        m.colored[c.index()] = 1;
    }
    m
}

fn produce_mana(game: &mut Game, d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    let colors = imprinted_colors(game, cx.source);
    if colors.is_empty() {
        return Some(Mana::default());
    }
    let unpaid = cx.unpaid.clone();
    let chosen = mana_type_among(game, d, cx.seat, &unpaid, &colors, false, false)?;
    Some(match chosen {
        Some(c) => Mana::of(c, 1),
        None => Mana::default(),
    })
}
