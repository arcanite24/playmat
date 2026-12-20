//! Flotsam // Jetsam: "Each opponent mills three cards, then you may cast a spell from each opponent's graveyard
//! without paying its mana cost. If a spell cast this way would be put into a graveyard, exile it instead."

use super::*;

const EXILE_HANDLER: &str = "FlotsamJetsam.JetsamExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FlotsamJetsam.JetsamEffect", apply),
    Handler::replacement(
        "FlotsamJetsam.JetsamExileEffect",
        &[EventType::ZoneChange],
        exile_applies,
        exile_replace,
    ),
];

/// For each opponent with at least one nonland card in their graveyard, optionally chooses one nonland card (not
/// targeted), registers a spell-only graveyard exile replacement for each chosen card (`MageObjectReference(card,
/// game, 1)`), and offers casting them without paying their mana costs.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for i in 1..game.seats() {
        let opp = (you + i) % game.seats();
        if game.player(opp).lost {
            continue;
        }
        let nonlands: Vec<ObjId> = game
            .player(opp)
            .graveyard
            .iter()
            .copied()
            .filter(|c| !game.obj(*c).is(CardType::Land))
            .collect();
        if nonlands.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, you, &nonlands, &nonlands, 0, 1, "choose a nonland card")?;
        if let Some(&c) = chosen.first() {
            cards.push(c);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    let static_eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": EXILE_HANDLER})).ok()?;
    let targets: Vec<Target> = cards.iter().copied().map(Target::Obj).collect();
    cx.run_on(game, d, &[static_eff], targets);
    super::etali_primal_storm::cast_multiple_for_free(game, d, cx, you, cards)
}

/// Matches the cast spell object (`zcc + 1` relative to when it was chosen in the graveyard) leaving the stack for a
/// graveyard.
fn exile_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    ev.from == Some(Zone::Stack)
        && ev.to == Some(Zone::Graveyard)
        && cx
            .targets
            .iter()
            .any(|(t, zcc)| *t == Target::Obj(id) && game.obj(id).zcc == zcc.saturating_add(1))
}

fn exile_replace(_: &mut Game, _: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}
