//! Kaboom!: "Choose any number of target players or planeswalkers. For each of them, reveal cards from the top of
//! your library until you reveal a nonland card, Kaboom! deals damage equal to that card's mana value to that player
//! or planeswalker, then you put the revealed cards on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Kaboom.KaboomEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    let targets: Vec<Target> = cx.legal.first().cloned().unwrap_or_default();
    for target in targets {
        let mut revealed: Vec<ObjId> = Vec::new();
        let mut nonland: Option<ObjId> = None;
        for &c in &game.player(you).library {
            revealed.push(c);
            if !game.obj(c).def.is(CardType::Land) {
                nonland = Some(c);
                break;
            }
        }
        if !revealed.is_empty() {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc: src_zcc,
                paren: false,
                cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
            });
        }
        if let Some(card) = nonland {
            let dmg = game.obj(card).def.mana_value() as i32;
            if dmg > 0 {
                deal_damage(game, src, target, dmg, false);
            }
        }
        if !revealed.is_empty() {
            let mut rest = revealed;
            let mut ordered: Vec<ObjId> = Vec::new();
            while rest.len() > 1 {
                let chosen =
                    choose_cards(game, d, you, &rest, &rest, 1, 1, "card to put on the bottom of your library")?;
                let Some(&c) = chosen.first() else {
                    break;
                };
                rest.retain(|&x| x != c);
                ordered.push(c);
            }
            ordered.extend(rest);
            let lib = &mut game.player_mut(you).library;
            lib.retain(|c| !ordered.contains(c));
            lib.extend(ordered);
        }
    }
    Some(())
}
