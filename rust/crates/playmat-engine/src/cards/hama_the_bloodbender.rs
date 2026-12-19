//! Hama, the Bloodbender: "When Hama enters, target opponent mills three cards. Exile up to one noncreature, nonland
//! card from that player's graveyard. For as long as you control Hama, you may cast the exiled card during your turn
//! by waterbending {X} rather than paying its mana cost, where X is its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HamaTheBloodbender.HamaTheBloodbenderExileEffect", apply),
    Handler::as_though("HamaTheBloodbender.HamaTheBloodbenderCastEffect", AsThough::Play(play))
        .on_start(point)
        .lasting(),
];

/// Exiles up to one noncreature, nonland card from the targeted opponent's graveyard and allows casting it during your
/// turn by waterbending {X} (where X is its mana value) for as long as you control Hama
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let possible: Vec<ObjId> = game
        .player(opponent)
        .graveyard
        .iter()
        .copied()
        .filter(|c| !game.obj(*c).is(CardType::Creature) && !game.obj(*c).is(CardType::Land))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, 1, "noncreature, nonland card to exile")?;
    let Some(&card) = chosen.first() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    game.exiled_for_source.push((cx.source_id(), cx.source.1, card));
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let handler =
        serde_json::from_value(serde_json::json!("HamaTheBloodbender.HamaTheBloodbenderCastEffect")).ok()?;
    cx.run_on(
        game,
        d,
        &[EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        }],
        vec![Target::Obj(card)],
    );
    Some(())
}

/// Records the exiled card and this source permanent, each with its current zone-change count
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    if let Some((Target::Obj(card), _)) = cx.targets.first() {
        out.push((Target::Obj(*card), game.obj(*card).zcc));
    }
    out.push((Target::Obj(cx.source), game.obj(cx.source).zcc));
    Some(out)
}

/// Allows casting the exiled card during your turn by waterbending {X} while you still control this permanent
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) {
        return None;
    }
    if cx.target_obj(game, 0) != Some(id) || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let src = cx.target_obj(game, 1)?;
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).controller != seat {
        return None;
    }
    Some(PlayWay {
        mana: Some(ManaCost::default()),
        costs: vec![CostDef::WaterbendCost { amount: face.mana_value() }],
    })
}
