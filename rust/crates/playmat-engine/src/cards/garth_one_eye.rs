//! Garth One-Eye: "{T}: Choose a card name that hasn't been chosen from among Disenchant, Braingeyser, Terror, Shivan
//! Dragon, Regrowth, and Black Lotus. Create a copy of the card with the chosen name. You may cast the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GarthOneEye.GarthOneEyeEffect", apply)];

const CARDS: &[(&str, &str)] = &[
    (
        "Disenchant",
        r#"{"abilities":[{"class":"SpellAbility"}],"cost":"{1}{W}","name":"Disenchant","set":"FDN","spell":{"effects":[{"class":"DestroyTargetEffect"}],"rule":"destroy target artifact or enchantment.","targets":[{"class":"TargetPermanent","filter":[{"p":"or","xs":[{"p":"type","t":"ARTIFACT"},{"p":"type","t":"ENCHANTMENT"}]}]}]},"types":["INSTANT"]}"#,
    ),
    (
        "Braingeyser",
        r#"{"abilities":[{"class":"SpellAbility"}],"cost":"{X}{U}{U}","name":"Braingeyser","set":"SUM","spell":{"effects":[{"amount":{"v":"x"},"class":"DrawCardTargetEffect"}],"rule":"target player draws X cards.","targets":[{"class":"TargetPlayer"}]},"types":["SORCERY"]}"#,
    ),
    (
        "Terror",
        r#"{"abilities":[{"class":"SpellAbility"}],"cost":"{1}{B}","name":"Terror","set":"10E","spell":{"effects":[{"class":"DestroyNoRegenerateTargetEffect"}],"rule":"destroy target nonartifact, nonblack creature. It can't be regenerated.","targets":[{"class":"TargetPermanent","filter":[{"p":"type","t":"CREATURE"},{"p":"not","x":{"p":"type","t":"ARTIFACT"}},{"p":"not","x":{"c":"B","p":"color"}}]}]},"types":["INSTANT"]}"#,
    ),
    (
        "Shivan Dragon",
        r#"{"abilities":[{"class":"SpellAbility"},{"class":"FlyingAbility"},{"class":"SimpleActivatedAbility","cost":[{"class":"ManaCost","cost":"{R}"}],"effects":[{"class":"BoostSourceEffect","duration":"EndOfTurn","power":1,"toughness":0}],"rule":"{R}: {this} gets +1/+0 until end of turn."}],"cost":"{4}{R}{R}","name":"Shivan Dragon","power":5,"set":"FDN","subtypes":["Dragon"],"toughness":5,"types":["CREATURE"]}"#,
    ),
    (
        "Regrowth",
        r#"{"abilities":[{"class":"SpellAbility"}],"cost":"{1}{G}","name":"Regrowth","set":"SUM","spell":{"effects":[{"class":"ReturnToHandTargetEffect"}],"rule":"return target card from your graveyard to your hand.","targets":[{"class":"TargetCardInGraveyard","filter":[{"p":"owner","who":"you"}]}]},"types":["SORCERY"]}"#,
    ),
    (
        "Black Lotus",
        r#"{"abilities":[{"class":"SpellAbility"},{"amount":3,"class":"AnyColorManaAbility","cost":[{"class":"SacrificeSourceCost"}],"rule":"{T}, Sacrifice {this}: Add three mana of any one color."}],"cost":"{0}","name":"Black Lotus","set":"2ED","types":["ARTIFACT"]}"#,
    ),
];

/// Tracks chosen names per Garth One-Eye instance via `game_watch`, creates a token card copy in exile (avoiding
/// `Zone::Outside` sideboard accounting), and offers to cast it paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let key = format!("garth_one_eye_{}_{}", src.0, zcc);
    let mut used = game.get_game_watch(&key, src);

    let remaining: Vec<usize> = (0..CARDS.len()).filter(|&i| (used & (1 << i)) == 0).collect();
    let chosen_idx = match remaining.len() {
        0 => return Some(()),
        1 => remaining[0],
        _ => {
            let choices: Vec<String> = remaining.iter().map(|&i| CARDS[i].0.to_string()).collect();
            let q = Query::Choice { message: "Select a choice".into(), choices };
            loop {
                match ask(game, d, you, &q) {
                    Answer::Text(t) => {
                        if let Some(&idx) = remaining.iter().find(|&&i| CARDS[i].0 == t) {
                            break idx;
                        }
                    }
                    Answer::Stop => return None,
                    _ => {}
                }
            }
        }
    };

    used |= 1 << chosen_idx;
    game.set_game_watch(&key, src, used);

    let (name, json) = CARDS[chosen_idx];
    if !choose_use(game, d, you, &format!("Cast {name}?"))? {
        return Some(());
    }

    let Ok(cj) = serde_json::from_str::<crate::card::CardJson>(json) else {
        return Some(());
    };
    let Ok(def) = crate::card::CardDef::from_json(cj) else {
        return Some(());
    };
    let copy = game.create_obj(Arc::new(def), you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;

    let before = game.clone();
    let cast_ok = cast(game, d, you, copy);
    if d.stopped() {
        return None;
    }
    if !cast_ok {
        *game = before;
        Arc::make_mut(&mut game.exile).retain(|&x| x != copy);
    }
    Some(())
}
