//! Cards as data. Each ability, effect and target is tagged with the Java framework class it mirrors and carries that
//! class's constructor arguments, so `rust/tools/transpile.py` can write cards from `Mage.Sets` mechanically. A card
//! whose JSON names a class this engine doesn't have fails to load: it isn't in the engine.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, PartialOrd, Ord)]
pub enum Color {
    W,
    U,
    B,
    R,
    G,
}

impl Color {
    pub const ALL: [Color; 5] = [Color::W, Color::U, Color::B, Color::R, Color::G];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Mana as an amount of each kind: white, blue, black, red, green, colorless.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Mana {
    #[serde(default)]
    pub colored: [u32; 5],
    #[serde(default)]
    pub colorless: u32,
}

impl Mana {
    pub fn of(color: Color, n: u32) -> Mana {
        let mut m = Mana::default();
        m.colored[color.index()] = n;
        m
    }

    pub fn total(&self) -> u32 {
        self.colored.iter().sum::<u32>() + self.colorless
    }
}

/// A mana cost: `{2}{R}{R}`, `{X}{G}`, `{C}`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManaCost {
    pub generic: u32,
    pub colored: [u32; 5],
    pub colorless: u32,
    pub x: u32,
    /// of `colored`, the phyrexian symbols (`{W/P}`): each payable with 2 life instead
    pub phyrexian: [u32; 5],
    /// hybrid symbols (`{G/W}`): each paid with either color, the first tried first
    pub hybrid: Vec<(usize, usize)>,
    /// of `hybrid`, the hybrid phyrexian symbols (`{G/W/P}`): each payable with 2 life instead
    pub hybrid_phyrexian: Vec<(usize, usize)>,
    /// monocolored hybrid symbols (`{2/R}`, `MonoHybridManaCost`): each paid with its color or two generic mana
    pub mono: Vec<usize>,
    /// colorless hybrid symbols (`{C/W}`, `ColorlessHybridManaCost`): each paid with `{C}` or its color
    pub colorless_hybrid: Vec<usize>,
    /// of a payment's unpaid part, the monocolored hybrid symbols with one generic mana paid: still paid in full by
    /// their color, or by one more generic (a `MonoHybridManaCost` is unpaid until its color or two generic)
    pub mono_half: Vec<usize>,
    /// snow symbols (`{S}`, `SnowManaCost`): one generic mana each, from a snow source only. The playable check
    /// counts them as generic (`SnowManaCost.testPay`); the payment takes them after hybrid and before generic
    /// (`ManaCostsImpl.assignPayment`), from mana a snow permanent made (its source filter)
    pub snow: u32,
    /// printed with no mana cost (`""`, Ancestral Vision, Living End): unpayable as a normal cast (MTG 118.6)
    pub unpayable: bool,
    pub text: String,
}

impl ManaCost {
    pub fn parse(text: &str) -> Result<ManaCost, String> {
        let mut cost = ManaCost { text: text.to_string(), ..ManaCost::default() };
        let mut rest = text.trim();
        while !rest.is_empty() {
            if !rest.starts_with('{') {
                return Err(format!("bad mana cost {:?}", text));
            }
            let end = rest.find('}').ok_or_else(|| format!("bad mana cost {:?}", text))?;
            let symbol = &rest[1..end];
            match symbol {
                "W" => cost.colored[0] += 1,
                "U" => cost.colored[1] += 1,
                "B" => cost.colored[2] += 1,
                "R" => cost.colored[3] += 1,
                "G" => cost.colored[4] += 1,
                "C" => cost.colorless += 1,
                "S" => cost.snow += 1,
                "X" => cost.x += 1,
                p if p.len() == 3 && &p[1..2] == "/" && "WUBRG".contains(&p[..1]) && "WUBRG".contains(&p[2..]) => {
                    cost.hybrid.push(("WUBRG".find(&p[..1]).unwrap(), "WUBRG".find(&p[2..]).unwrap()));
                }
                p if p.len() == 3 && p.starts_with("2/") && "WUBRG".contains(&p[2..]) => {
                    cost.mono.push("WUBRG".find(&p[2..]).unwrap());
                }
                p if p.len() == 3 && p.starts_with("C/") && "WUBRG".contains(&p[2..]) => {
                    cost.colorless_hybrid.push("WUBRG".find(&p[2..]).unwrap());
                }
                p if p.len() == 5
                    && &p[1..2] == "/"
                    && p.ends_with("/P")
                    && "WUBRG".contains(&p[..1])
                    && "WUBRG".contains(&p[2..3]) =>
                {
                    let pair = ("WUBRG".find(&p[..1]).unwrap(), "WUBRG".find(&p[2..3]).unwrap());
                    cost.hybrid.push(pair);
                    cost.hybrid_phyrexian.push(pair);
                }
                p if p.len() == 3 && p.ends_with("/P") => {
                    let k = "WUBRG".find(&p[..1]).ok_or_else(|| format!("mana symbol {{{}}} not supported", p))?;
                    cost.colored[k] += 1;
                    cost.phyrexian[k] += 1;
                }
                n => {
                    cost.generic += n.parse::<u32>().map_err(|_| format!("mana symbol {{{}}} not supported", n))?;
                }
            }
            rest = &rest[end + 1..];
        }
        Ok(cost)
    }

    pub fn mana_value(&self) -> u32 {
        self.generic
            + self.colored.iter().sum::<u32>()
            + self.colorless
            + self.hybrid.len() as u32
            + self.colorless_hybrid.len() as u32
            + self.snow
            + 2 * self.mono.len() as u32
            + self.mono_half.len() as u32
    }

    /// the cost with its snow symbols as generic ones: what the playable check tests (`SnowManaCost`'s options are
    /// one generic mana)
    pub fn snow_as_generic(&self) -> ManaCost {
        let mut c = self.clone();
        c.generic += c.snow;
        c.snow = 0;
        c
    }

    pub fn colors(&self) -> Vec<Color> {
        Color::ALL
            .iter()
            .copied()
            .filter(|c| {
                self.colored[c.index()] > 0
                    || self.hybrid.iter().any(|(a, b)| *a == c.index() || *b == c.index())
                    || self.mono.contains(&c.index())
                    || self.colorless_hybrid.contains(&c.index())
            })
            .collect()
    }

    /// the symbols of a color, hybrid ones included (devotion)
    /// The symbols of either color, a hybrid of both counted once (devotion to two colors)
    pub fn symbols_of_either(&self, c: Color, c2: Color) -> u32 {
        let (i, j) = (c.index(), c2.index());
        self.colored[i]
            + if i == j { 0 } else { self.colored[j] }
            + self.hybrid.iter().filter(|(a, b)| [*a, *b].iter().any(|x| *x == i || *x == j)).count() as u32
            + self.mono.iter().filter(|m| **m == i || **m == j).count() as u32
            + self.colorless_hybrid.iter().filter(|m| **m == i || **m == j).count() as u32
    }

    pub fn symbols_of(&self, c: Color) -> u32 {
        self.colored[c.index()]
            + self.hybrid.iter().filter(|(a, b)| *a == c.index() || *b == c.index()).count() as u32
            + self.mono.iter().filter(|m| **m == c.index()).count() as u32
            + self.colorless_hybrid.iter().filter(|m| **m == c.index()).count() as u32
    }

    pub fn is_empty(&self) -> bool {
        self.mana_value() == 0 && self.x == 0
    }

    /// Whether two mana costs require the same payment (ignoring original printed text).
    pub fn same_cost(&self, other: &ManaCost) -> bool {
        self.generic == other.generic
            && self.colored == other.colored
            && self.colorless == other.colorless
            && self.x == other.x
            && self.phyrexian == other.phyrexian
            && self.hybrid == other.hybrid
            && self.hybrid_phyrexian == other.hybrid_phyrexian
            && self.mono == other.mono
            && self.colorless_hybrid == other.colorless_hybrid
            && self.mono_half == other.mono_half
            && self.snow == other.snow
            && self.unpayable == other.unpayable
    }

    /// Formats this mana cost as canonical `{SYMBOL}` tokens for client rendering.
    pub fn to_symbols(&self) -> Vec<String> {
        if self.unpayable {
            return Vec::new();
        }
        const LETTERS: [&str; 5] = ["W", "U", "B", "R", "G"];
        let mut out = Vec::new();
        for _ in 0..self.x {
            out.push("{X}".to_string());
        }
        if self.generic > 0 {
            out.push(format!("{{{}}}", self.generic));
        }
        for _ in 0..self.colorless {
            out.push("{C}".to_string());
        }
        for _ in 0..self.snow {
            out.push("{S}".to_string());
        }
        for &c in &self.mono {
            if let Some(letter) = LETTERS.get(c) {
                out.push(format!("{{2/{letter}}}"));
            }
        }
        for &c in &self.mono_half {
            if let Some(letter) = LETTERS.get(c) {
                out.push(format!("{{1/{letter}}}"));
            }
        }
        for &c in &self.colorless_hybrid {
            if let Some(letter) = LETTERS.get(c) {
                out.push(format!("{{C/{letter}}}"));
            }
        }
        let mut remaining_hp = self.hybrid_phyrexian.clone();
        let mut hybrid_regular = Vec::new();
        let mut hybrid_phyrex = Vec::new();
        for &(a, b) in &self.hybrid {
            if let (Some(la), Some(lb)) = (LETTERS.get(a), LETTERS.get(b)) {
                if let Some(pos) = remaining_hp.iter().position(|pair| *pair == (a, b)) {
                    remaining_hp.swap_remove(pos);
                    hybrid_phyrex.push(format!("{{{la}/{lb}/P}}"));
                } else {
                    hybrid_regular.push(format!("{{{la}/{lb}}}"));
                }
            }
        }
        out.extend(hybrid_regular);
        out.extend(hybrid_phyrex);
        for i in 0..5 {
            let letter = LETTERS[i];
            let regular = self.colored[i].saturating_sub(self.phyrexian[i]);
            for _ in 0..regular {
                out.push(format!("{{{letter}}}"));
            }
            for _ in 0..self.phyrexian[i] {
                out.push(format!("{{{letter}/P}}"));
            }
        }
        if out.is_empty() {
            out.push("{0}".to_string());
        }
        out
    }

    /// this cost and another, as one (an additional cost added to a spell's)
    pub fn plus(&self, other: &ManaCost) -> ManaCost {
        let mut c = self.clone();
        c.generic += other.generic;
        for i in 0..5 {
            c.colored[i] += other.colored[i];
        }
        c.colorless += other.colorless;
        c.x += other.x;
        for i in 0..5 {
            c.phyrexian[i] += other.phyrexian[i];
        }
        c.hybrid.extend(other.hybrid.iter().copied());
        c.hybrid_phyrexian.extend(other.hybrid_phyrexian.iter().copied());
        c.mono.extend(other.mono.iter().copied());
        c.colorless_hybrid.extend(other.colorless_hybrid.iter().copied());
        c.mono_half.extend(other.mono_half.iter().copied());
        c.snow += other.snow;
        c.text.push_str(&other.text);
        c
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CardType {
    Artifact,
    Battle,
    Creature,
    Enchantment,
    Instant,
    Kindred,
    Land,
    Planeswalker,
    Sorcery,
}

/// Targets, named after the Java target classes. Every target of permanents is a `TargetPermanent` with a filter
/// (the Java classes for creatures, lands, "you control"… only fix the filter); `min` below `max` is "up to".
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "class")]
pub enum TargetDef {
    /// any target: a creature, player, planeswalker or battle
    TargetAnyTarget {
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
        /// "any other target": not the source
        #[serde(default)]
        another: bool,
        /// not one of the ability's earlier targets (`AnotherTargetPredicate`: Drakuseth's "other targets")
        #[serde(default)]
        not_first: bool,
        /// an amount divided among the targets as they're chosen (`TargetAnyTargetAmount`)
        #[serde(default)]
        distribute: Option<Amount>,
        /// `XTargetsCountAdjuster`: X targets (up to X when `min` is 0), the spell's X; none for X 0
        #[serde(default)]
        x_count: bool,
        /// `TargetsCountAdjuster(value)`: that many targets (up to that many when `min` is 0), the value as the
        /// spell or ability is put on the stack; none for 0
        #[serde(default)]
        count: Option<Amount>,
    },
    /// a player; "any number of target players" is `min` 0, `max` 99 (`TargetPlayer(0, Integer.MAX_VALUE, false)`)
    TargetPlayer {
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    TargetOpponent,
    /// `TheLordOfPainTargetAdjuster`: target player other than the controller of the triggering `cast_spell`
    TargetOtherPlayer,
    /// a permanent chosen by an opponent (`TargetOpponentsChoicePermanent`)
    TargetOpponentsChoicePermanent {
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
        /// `setTargetController(opponent)` on a regular `TargetPermanent` (`Bladegriff Prototype`): auto-choose checks
        /// the ability's controller (`seat`), not `asker`
        #[serde(default)]
        keep_controller_auto: bool,
    },
    /// a permanent chosen by the active/attacking player (`target.setTargetController(activePlayer)`, e.g. Curse of Inertia)
    TargetActiveChoicePermanent {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// a permanent chosen by the defending player (`Erithizon`: `target.setTargetController(defendingPlayer)`)
    TargetDefendingChoicePermanent {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// any target chosen by an opponent (`Cuombajj Witches`)
    TargetOpponentsChoiceAnyTarget,
    /// a card in your graveyard chosen by an opponent (`Mausoleum Turnkey`)
    TargetOpponentsChoiceCardInYourGraveyard {
        #[serde(default)]
        filter: Filter,
    },
    /// a spell on the stack, of the filter
    TargetSpell {
        #[serde(default)]
        filter: Filter,
        /// "up to one target spell" (`TargetSpell(0, 1, filter)`)
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// an activated or triggered ability on the stack (`TargetActivatedOrTriggeredAbility`), named by its source
    /// Consign to Memory: a triggered ability or a colorless spell on the stack
    TargetTriggeredAbilityOrColorlessSpell,
    TargetStackAbility {
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// a spell or an ability on the stack of the filter (`TargetStackObject` with a `FilterStackObject`), an ability
    /// named by its source as `TargetStackAbility`'s are; a spell can target itself, as Java's offers it
    TargetStackObject {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// any other spell (of `spell_filter`, when there is one), or a permanent of the filter
    /// (`FilterSpellOrPermanent`'s spell and permanent filters)
    TargetSpellOrPermanent {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        spell_filter: Option<Filter>,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// a permanent of the filter
    TargetPermanent {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
        /// `TargetAmount`: this much is divided among the chosen targets as they're chosen (at most one target per
        /// point)
        #[serde(default)]
        distribute: Option<Amount>,
        /// `XTargetsCountAdjuster`: X targets (up to X when `min` is 0), the spell's X; none for X 0
        #[serde(default)]
        x_count: bool,
        /// `TargetsCountAdjuster(value)`: that many targets (up to that many when `min` is 0), the value as the
        /// spell or ability is put on the stack; none for 0
        #[serde(default)]
        count: Option<Amount>,
    },
    TargetPlayerOrPlaneswalker,
    /// a player (an opponent with `opponents`) or a permanent of the filter (`TargetPermanentOrPlayer` with a
    /// `FilterPermanentOrPlayer`: Onakke Javelineer's "player or battle")
    TargetPermanentOrPlayer {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        opponents: bool,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// an opponent or a planeswalker an opponent controls
    TargetOpponentOrPlaneswalker,
    /// a card in a graveyard (`TargetCardInGraveyard`, or `…InYourGraveyard` with the "you" owner predicate)
    TargetCardInGraveyard {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
        /// all from one graveyard: the first card's (`TargetCardInASingleGraveyard`)
        #[serde(default)]
        single: bool,
        /// up to the spell's X (Kozilek's Command's adjuster; X 0 is any number, as Java's max 0)
        #[serde(default)]
        max_x: bool,
        /// `XTargetsCountAdjuster`: X targets (up to X when `min` is 0), the spell's X; none for X 0
        #[serde(default)]
        x_count: bool,
        /// `TargetsCountAdjuster(value)`: that many targets (up to that many when `min` is 0), the value as the
        /// spell or ability is put on the stack; none for 0
        #[serde(default)]
        count: Option<Amount>,
        /// and permanents of this filter on the battlefield (`TargetCardInGraveyardBattlefieldOrStack`: Angel of
        /// Serenity's "creatures from the battlefield and/or creature cards from graveyards")
        #[serde(default)]
        permanents: Option<Filter>,
        /// and cards in exile of this filter (`TargetCardInYourGraveyardOrExile`: Sorceress's Schemes)
        #[serde(default)]
        exiled: Option<Filter>,
    },
    /// a card in exile (`TargetCardInExile`)
    TargetCardInExile {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// a permanent on the battlefield or a suspended card in exile (`TargetPermanentOrSuspendedCard`)
    TargetPermanentOrSuspendedCard {
        #[serde(default)]
        perm_filter: Filter,
        #[serde(default)]
        card_filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// wrapper around any target with `target.setRandom(true)`: chooses legal targets at random
    RandomTarget {
        inner: Box<TargetDef>,
    },
    /// a player matching a named player-filter predicate (`TargetPlayer(min, max, false, filter)`)
    TargetFilteredPlayer {
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
        kind: String,
    },
    /// a player chosen without targeting (`TargetPlayer(min, max, true)`: Lodestone Bauble)
    ChoosePlayer {
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// any target that was dealt damage this turn (`TargetPermanentOrPlayer` with `DamagedThisTurnPredicate`: Needle Drop)
    TargetDamagedAnyTarget,
    /// another permanent of `filter` or player distinct from an earlier target (`FilterCreaturePlayerOrPlaneswalker`
    /// with `AnotherTargetPredicate`: Captain's Maneuver)
    TargetPermanentOrPlayerNotFirst {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        opponents: bool,
    },
    /// a card in a graveyard, a permanent on the battlefield, or a spell on the stack
    /// (`TargetCardInGraveyardBattlefieldOrStack`: Endless Detour)
    TargetCardInGraveyardBattlefieldOrStack {
        #[serde(default)]
        gy_filter: Filter,
        #[serde(default)]
        bf_filter: Filter,
        #[serde(default)]
        stack_filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// `SelectiveSnareAdjuster`: choose a creature type as you cast this, then target X creatures of that type
    TargetChosenCreatureTypePermanent {
        #[serde(default)]
        x_count: bool,
    },
    /// `AphettoDredgingAdjuster`: choose a creature type as you cast this, then target min..=max creature cards of that type in your graveyard
    TargetChosenCreatureTypeCardInYourGraveyard {
        #[serde(default)]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// `ConfusionInTheRanksAdjuster`: the entering permanent's controller chooses target permanent another player controls matching `filter`
    TargetEnteringControllerChoicePermanent {
        #[serde(default)]
        filter: Filter,
    },
    /// `DeathMatchAdjuster` / `PandemoniumAdjuster`: permanent or any target chosen by the entering permanent's controller
    TargetEnteringControllerChoice {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        any_target: bool,
    },
    /// `GethsSummonsAdjuster`: up to one target creature card from an opponent's graveyard if that opponent has >=3 poison counters
    TargetCorruptedOpponentsGraveyardCreature,
}

impl TargetDef {
    /// The same target for exactly one object or player (`chooseNewTarget`'s one target at a time)
    pub fn single(&self) -> TargetDef {
        let mut t = self.clone();
        match &mut t {
            TargetDef::TargetAnyTarget { min, max, .. }
            | TargetDef::TargetPermanent { min, max, .. }
            | TargetDef::TargetOpponentsChoicePermanent { min, max, .. }
            | TargetDef::TargetActiveChoicePermanent { min, max, .. }
            | TargetDef::TargetDefendingChoicePermanent { min, max, .. }
            | TargetDef::TargetSpell { min, max, .. }
            | TargetDef::TargetSpellOrPermanent { min, max, .. }
            | TargetDef::TargetPermanentOrPlayer { min, max, .. }
            | TargetDef::TargetPermanentOrSuspendedCard { min, max, .. }
            | TargetDef::TargetCardInGraveyardBattlefieldOrStack { min, max, .. }
            | TargetDef::TargetChosenCreatureTypeCardInYourGraveyard { min, max }
            | TargetDef::TargetStackObject { min, max, .. }
            | TargetDef::TargetCardInGraveyard { min, max, .. }
            | TargetDef::TargetCardInExile { min, max, .. }
            | TargetDef::TargetFilteredPlayer { min, max, .. }
            | TargetDef::ChoosePlayer { min, max } => {
                *min = 1;
                *max = 1;
            }
            TargetDef::RandomTarget { inner } => {
                **inner = inner.single();
            }
            _ => {}
        }
        match &mut t {
            TargetDef::TargetAnyTarget { count, .. }
            | TargetDef::TargetPermanent { count, .. }
            | TargetDef::TargetCardInGraveyard { count, .. } => *count = None,
            _ => {}
        }
        t
    }
}

fn one_i32() -> i32 {
    1
}

fn two_i32() -> i32 {
    2
}

fn one_u32() -> u32 {
    1
}

fn one() -> usize {
    1
}

fn default_true() -> bool {
    true
}

/// How long a continuous effect lasts (Java's `Duration`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Duration {
    EndOfTurn,
    EndOfCombat,
    WhileOnBattlefield,
    WhileOnStack,
    UntilYourNextTurn,
    UntilYourNextUpkeepStep,
    UntilEndOfYourNextTurn,
    UntilSourceLeaves,
    WhileControlled,
}

/// How long a `BecomesBasicLandTargetEffect` lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum LandBecomesDuration {
    EndOfTurn,
    EndOfGame,
    UntilSourceLeavesBattlefield,
}

/// `ComparisonType`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Cmp {
    FewerThan,
    MoreThan,
    EqualTo,
    OrLess,
    OrGreater,
}

impl Cmp {
    pub fn holds(self, a: i32, b: i32) -> bool {
        match self {
            Cmp::FewerThan => a < b,
            Cmp::MoreThan => a > b,
            Cmp::EqualTo => a == b,
            Cmp::OrLess => a <= b,
            Cmp::OrGreater => a >= b,
        }
    }
}

/// One of a filter's predicates (Java's `Predicate`s). "You" is the filter's source's controller, or the player
/// choosing targets.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "p", rename_all = "snake_case")]
pub enum Pred {
    /// `PairedPredicate`: whether a creature is paired via soulbond
    Paired {
        #[serde(default)]
        v: bool,
    },
    /// `TheRingEmblemPredicate`: whether a creature is a Ring-bearer
    RingBearer,
    /// a spell that targets a permanent of the filter (`TargetsPermanentPredicate`)
    TargetsPermanent {
        filter: Filter,
    },
    /// a stack object of a kind: "spell" (Java's `instanceof Spell`), "activated" or "triggered" ability
    StackObject {
        kind: String,
    },
    /// a spell or ability with this many targets, in every chosen mode (`NumberOfTargetsPredicate`)
    NumberOfTargets {
        n: usize,
    },
    /// a spell whose targets are one permanent of the filter and nothing else, chosen once or more
    /// (`HasOnlySingleTargetPermanentPredicate`)
    SingleTargetPermanent {
        filter: Filter,
    },
    /// its mana cost is one of these (Urza's Saga's "{0} or {1}")
    ManaCostIn {
        costs: Vec<String>,
    },
    /// `ManaValueEqualToCountersSourceCountPredicate`: mana value equal to the source's counters of this kind (as it
    /// last was on the battlefield); with `cmp`, compared so (`ManaValueCompareToCountersSourceCountPredicate`:
    /// Lady Octopus's `OR_LESS`)
    ManaValueEqualSourceCounters {
        counter: String,
        #[serde(default)]
        cmp: Option<Cmp>,
    },
    /// this creature convoked the source spell (`ConvokedSourcePredicate`)
    ConvokedSource,
    /// this spell on the stack targets a player (`TargetsPlayerPredicate`)
    TargetsPlayer,
    /// this spell on the stack targets only a single player (`TargetsOnlyOnePlayerPredicate`: Rebound)
    TargetsOnlyOnePlayer,
    /// attacking you or a planeswalker you control (`FilterCreatureAttackingYou(true)`)
    AttackingYouOrPlaneswalker,
    /// attacking you specifically (`WatchdogFilter`)
    AttackingYou,
    /// `ManaValueLessThanOrEqualToSourcePowerPredicate`: mana value at most the source's power (as it last was)
    ManaValueAtMostSourcePower,
    /// `TargetCardWithDifferentNameInLibrary`: a card not named as one already chosen in the library search going on
    /// (`Game::searching`)
    DifferentName,
    /// `TargetCardAndOrCardInLibrary`: at most one card matching `a` and/or at most one card matching `b`
    /// (`Aang's Journey`, `Invert // Invent`)
    AndOr {
        a: Box<Pred>,
        b: Box<Pred>,
    },
    /// `PowerTargetAdjuster(value, cmp)`: power compared with a dynamic amount (`Legacy's Allure`)
    PowerCompareAmount {
        cmp: Cmp,
        amount: Amount,
    },
    /// `ManaValueTargetAdjuster(value, cmp)`: mana value compared with a dynamic amount (`Custodi Soulcaller`)
    ManaValueCompareAmount {
        cmp: Cmp,
        amount: Amount,
    },
    /// `GreatestPowerControlledPredicate`: a permanent with the greatest power among the creatures its controller
    /// controls
    GreatestPowerControlled,
    /// `CardType.X.getPredicate()`
    Type {
        t: CardType,
    },
    /// `SubType.X.getPredicate()` (the subtype's printed name)
    Subtype {
        s: String,
    },
    /// `SuperType.X.getPredicate()`: "BASIC", "LEGENDARY"
    Supertype {
        s: String,
    },
    /// `ColorPredicate`
    Color {
        c: Color,
    },
    /// `TargetController.X.getControllerPredicate()`: "you" or "opponent"
    Controller {
        who: String,
    },
    /// `TargetController.X.getOwnerPredicate()`
    Owner {
        who: String,
    },
    /// `AnotherPredicate`: not the source
    Another,
    /// `ColorlessPredicate`
    Colorless,
    /// `AuraAttachedPredicate`: an Aura other than the source is attached to it
    AuraAttached,
    /// controlled by the ability's first target (a player, or a planeswalker's controller), while targets are
    /// chosen; any controller before that (Searing Blaze's `SearingBlazeTarget`)
    ControlledByFirstTarget,
    /// `MulticoloredPredicate`: two or more colors
    Multicolored,
    /// a spell no mana was spent to cast (`FILTER_SPELL_NO_MANA_SPENT`)
    NoManaSpent,
    /// a kicked spell (Elfhame Druid's mana)
    KickedSpell,
    /// `CommanderPredicate`: the object is a commander (`Queen's Diamond`)
    Commander,
    /// `ChosenCardTypePredicate`: matches a card type stored in source's `chosen_type` (`Arachne, Psionic Weaver`)
    ChosenCardType,
    /// `ChosenNamePredicate`: named the source's chosen name
    ChosenName,
    /// `AdventurePredicate`: a card with an Adventure
    Adventure,
    /// `DefendingPlayerControlsSourceAttackingPredicate`: controlled by defending player while source is attacking
    DefendingPlayerControlsSourceAttacking,
    /// `ManaValuePredicate`
    Mv {
        cmp: Cmp,
        n: i32,
    },
    Power {
        cmp: Cmp,
        n: i32,
    },
    Toughness {
        cmp: Cmp,
        n: i32,
    },
    /// `CastFromZonePredicate`: a spell cast from the zone ("graveyard", "exile", "hand"), or a card there
    CastFrom {
        zone: String,
    },
    /// `XManaValueTargetAdjuster`: mana value compared with the spell's X (the filter's source); `ability`: an
    /// activated ability's `ManaValueTargetAdjuster(GetXValue.instance, …)`, the X of the spell or ability
    ManaValueX {
        cmp: Cmp,
        #[serde(default)]
        ability: bool,
        /// a choice made as the spell resolves (`OneShotNonTargetEffect`'s adjuster, Black Sun's Twilight): the X
        /// of the resolving spell, which isn't on the stack any more
        #[serde(default)]
        resolving: bool,
    },
    /// `AnotherTargetPredicate`: not one of the ability's earlier targets (while its targets are chosen)
    AnotherTarget,
    /// a mana value none of this target's choices so far has (Agadeem's Awakening's "that each have a different
    /// mana value": its target's `possibleTargets` leaves out the chosen cards' mana values)
    /// `ManaValueUnlikeChosen`: mana value differs from any previously chosen target
    ManaValueUnlikeChosen,
    /// `SameCastingCostPredicate` (`Salvage Trader`): mana value equals the first chosen target's mana value
    SameManaValueAsFirstTarget,
    /// `BlockingOrBlockedBySourcePredicate`: blocking the source (`BLOCKING`), blocked by it (`BLOCKED_BY`), or
    /// either
    BlockingOrBlockedBySource {
        blocking: bool,
        blocked_by: bool,
    },
    /// `PowerTargetAdjuster`: power compared with the X of the spell or ability (the filter's source's)
    PowerX {
        cmp: Cmp,
    },
    /// `ToughnessTargetAdjuster`: toughness, the same way
    ToughnessX {
        cmp: Cmp,
    },
    /// `TappedPredicate.TAPPED` (true) or `.UNTAPPED`
    Tapped {
        v: bool,
    },
    /// `SharesColorWithSourcePredicate`: shares at least one color with the source
    SharesColorWithSource,
    /// `AttackingPredicate`
    Attacking,
    /// mentor: power less than the source's (`MentorAbilityPredicate`)
    PowerLessThanSource,
    /// `OldManOfTheSeaPredicate`: power less than or equal to the source's
    PowerAtMostSource,
    /// `SidisiRegentOfTheMireAdjuster`: mana value equal to `item.x + 1`
    ManaValueXPlusOne,
    /// `BillPottsPredicate` / `BillPottsAbilityPredicate`: spell or ability targets only source
    TargetsOnlySource,
    /// `VizierOfTheAnointed`: card has Embalm or Eternalize ability
    HasEmbalmOrEternalize,
    /// `NahiriLoyaltyPredicate`: mana value less than source's loyalty counters
    ManaValueLessThanSourceLoyalty,
    /// `ProfessorHojoPredicate`: stack object is an activated ability
    ActivatedAbility,
    /// `TheEnigmaJewelPredicate`: nonland with an activated ability
    NonlandWithActivatedAbility,
    /// `BladeOfSharedSoulsPredicate`: not the permanent currently attached to source
    NotAttachedPermanent,
    /// `PiratedCopyPredicate`: this creature or another creature with the same name as source
    PiratedCopyMatch,
    /// `RadiantPerformerPredicate`: stack object that targets only a single permanent or player
    RadiantPerformerStackObject,
    /// card owned by a specific seat (`MysteriousStrangerAdjuster`)
    OwnerSeat {
        seat: usize,
    },
    /// permanent controlled by a specific seat (`QuicksilverFountainAdjuster`)
    ControllerSeat {
        seat: usize,
    },
    /// `ZenosYaeGalvusChosenCreaturePredicate`: matches (or excludes) the creature chosen by source
    ZenosChosenCreature {
        v: bool,
    },
    /// `NikoDefiesDestinyManaCondition`: card/spell with a foretell ability
    HasForetell,
    /// attacking or blocking
    InCombat,
    /// face down (`FaceDownPredicate`): a face-down permanent or spell
    FaceDown,
    /// attacking and unblocked after blockers are declared (`UnblockedPredicate`)
    Unblocked,
    /// goaded (`GoadedPredicate`)
    Goaded,
    /// base power compared with `n` (`BasePowerPredicate`)
    BasePower {
        cmp: Cmp,
        n: i32,
    },
    /// base toughness compared with `n` (`BaseToughnessPredicate`)
    BaseToughness {
        cmp: Cmp,
        n: i32,
    },
    /// `TokenPredicate.TRUE` (true) or `.FALSE`
    Token {
        v: bool,
    },
    /// `CounterType.X.getPredicate()`: has at least one counter of the kind
    Counter {
        name: String,
        /// at least this many (`TargetHasCounterCondition`'s minimum)
        #[serde(default = "one_u32")]
        n: u32,
    },
    /// `ChosenSubtypePredicate`: of the creature type the source chose (`v`), or not
    ChosenSubtype {
        v: bool,
    },
    /// `AbilityPredicate(X.class)`: has the keyword
    Ability {
        a: Box<AbilityDef>,
    },
    /// `AbilityPredicate(X.class)` of an ability with parameters (toxic, kicker, cycling): has one of that class
    AbilityClass {
        class: String,
    },
    /// `NamePredicate`
    Name {
        n: String,
    },
    /// `CutDownPredicate`: total power and toughness `n` or less
    TotalPowerToughness {
        n: i32,
    },
    /// `PermanentPredicate`: a permanent card (not an instant or sorcery)
    PermanentCard,
    /// `MonocoloredPredicate`: exactly one color
    Monocolored,
    /// `CounterAnyPredicate`: a counter of any kind on it
    CounterAny,
    /// `EnteredThisTurnPredicate`
    EnteredThisTurn,
    /// a card put into a graveyard this turn, still there as that object (`PutIntoGraveFromBattlefieldThisTurnPredicate`
    /// with `battlefield`, else `PutIntoGraveFromAnywhereThisTurnPredicate`: `CardsPutIntoGraveyardWatcher`)
    ToGraveyardThisTurn {
        #[serde(default)]
        battlefield: bool,
    },
    /// it crewed the source this turn (`CrewedSourceThisTurnPredicate`, `CrewedVehicleWatcher`)
    CrewedSourceThisTurn,
    /// `AttachedToPredicate(filter)`: it's attached to a permanent of the filter (for the same player and source)
    AttachedTo {
        filter: Filter,
    },
    /// `EquippedPredicate`: an Equipment is attached to it
    Equipped,
    /// `EnchantedPredicate`: an Aura is attached to it
    Enchanted,
    /// `ModifiedPredicate`: a counter on it, an Equipment attached, or an Aura its controller controls
    Modified,
    /// renowned (`Permanent.isRenowned`: `RenownedTargetCondition`, Enshrouding Mist)
    Renowned,
    /// `WasDealtDamageThisTurnPredicate`
    DamagedThisTurn,
    /// `DamagedPlayerThisTurnPredicate(who)`: it dealt damage this turn to you ("you"), an opponent ("opponent") or
    /// any player ("any") (`PlayerDamagedBySourceWatcher`, as the object it is now)
    DamagedPlayerThisTurn {
        who: String,
    },
    /// `DamagedPlayerThisTurnPredicate(who, true)`: dealt combat damage this turn to `who`
    CombatDamagedPlayerThisTurn {
        who: String,
    },
    /// `ManaValueParityPredicate`: mana value is even (`even: true`) or odd (`even: false`)
    ManaValueParity {
        even: bool,
    },
    /// `ControlledFromStartOfControllerTurnPredicate`: controlled continuously since turn began (`!sick`)
    ControlledFromStartOfTurn,
    /// `MilledThisTurnPredicate`: card was milled into its graveyard this turn
    MilledThisTurn,
    /// `DefendingPlayerControlsNoSourcePredicate`: controlled by a defending player during combat
    DefendingPlayerControls,
    /// `BlockingPredicate`
    Blocking,
    /// `BlockedPredicate`: an attacking creature that's blocked (`Permanent.isBlocked`)
    Blocked,
    /// `FilterSuspendedCard`: a suspended card in exile
    Suspended,
    /// mana value at most a dynamic `Amount` (Kodama of the Center Tree's Soulshift X)
    MvAtMostDynamic {
        of: Box<Amount>,
    },
    /// `ManaSpentToCastPredicate`: the mana spent to cast it compared with `n`
    ManaSpent {
        cmp: Cmp,
        n: i32,
    },
    /// this permanent is the attached permanent or shares a creature type with it (`AttachedOrShareCreatureTypePredicate`)
    AttachedOrShareCreatureType,
    /// card exiled with the source permanent (`CardUtil.getExileZoneId(game, ability)`)
    ExiledWithSource,
    /// `BoxingRingPredicate`: same mana value as the entering creature
    SameManaValueAsEntering,
    /// `TargetTappedPermanentAsYouCast`: must be tapped while choosing targets on cast, ignored on resolve / SBA
    TappedAsCast,
    /// `EvilTwinPredicate` / `CallidusAssassinPredicate`: same name as the source permanent
    SameNameAsSource,
    /// `WasAttackBlockAlonePredicate`: was attacking alone or blocking alone this combat
    AttackedOrBlockedAlone,
    /// `LongRestTarget`: mana value distinct from already chosen targets in `chosen_before`
    DifferentManaValue,
    /// `OrcusPrinceOfUndeathTarget`: mana value plus sum of `chosen_before` mana values <= X
    TotalManaValueAtMostX,
    /// `ColfenorTheLastYewTargetAdjuster`: creature card with toughness less than the creature that died
    ToughnessLessThanDied,
    /// `ColfenorTheLastYewTargetAdjuster`: not the creature that died
    NotDiedCreature,
    /// `GaleWaterdeepProdigyAdjuster`: sorcery if the cast spell was an instant, else instant
    OtherSpellTypeThanCast,
    /// `HarnessTheStormAdjuster`: same name as the spell that triggered the cast ability
    SameNameAsCastSpell,
    /// `ConfusionInTheRanksAdjuster`: shares a card type with the entering permanent
    SharesCardTypeWithEntering,
    /// a predicate class a card declares for itself (or a framework one), written in Rust (`src/cards/`)
    Card {
        handler: crate::rules::cards::PredicateHandler,
    },
    Not {
        x: Box<Pred>,
    },
    Or {
        xs: Vec<Pred>,
    },
    And {
        xs: Vec<Pred>,
    },
    /// `AncientCellarspawnPredicate`: total mana spent to cast this spell is less than its mana value
    ManaPaidLessThanMv,
    /// `CycleOfLifePredicate`: permanent cast as a spell by `you` this turn (`spell.zcc + 1 == perm.zcc`)
    CastByYouThisTurn,
    /// `PawpatchRecruit`: permanent is not `checking_item`/`resolving_item`'s `entering` object
    NotTriggerEntering,
    /// `ShadowTheHedgehogPredicate`: spell had mana from an artifact spent to cast it
    ArtifactManaPaid,
    /// `IngaAndEsikaPredicate`: spell had at least `n` mana from creatures spent to cast it
    CreatureManaPaidAtLeast {
        n: u32,
    },
    /// `EverythingComesToDustPredicate`: artifact, enchantment, or creature sharing no creature type with any convoking creature
    EverythingComesToDust,
    /// `JandorsRingPredicate`: card was drawn this turn
    DrawnThisTurn,
    /// `JabarisInfluencePredicate`: creature attacked `you` this turn
    AttackedYouThisTurn,
    /// `EldaFirstCastCreatureSpellPredicate`: nonlegendary creature and `you` haven't cast a nonlegendary creature spell this turn
    FirstNonlegendaryCreatureSpellThisTurn,
    /// `ToughnessGreaterThanPowerPredicate`: creature's toughness is greater than its power
    ToughnessGreaterThanPower,
    /// `CaptainNghathrodWatcher`: artifact or creature card put into a graveyard from a library this turn
    PutIntoGyFromLibraryThisTurn,
    /// `GhostOfRamirezDePietroPredicate`: card discarded or put into a graveyard from a library this turn
    DiscardedOrMilledThisTurn,
    /// `TheLordOfPainPredicate`: spell is the first spell its controller cast this turn
    FirstSpellCastThisTurn,
    /// `VeteransVoiceAdjuster`: permanent is not attached by `source`
    NotAttachedToSource,
    /// `KineticOozeTargetAdjuster`: mana value is less than or equal to source's `cast_x`
    MvLeSourceCastX,
    /// `KineticOozeTargetAdjuster`: source's `cast_x` is at least `n`
    SourceCastXAtLeast {
        n: i32,
    },
}

/// A die-roll table's row: results `min` to `max`, and what's done on one (`RollDieWithResultTableEffect.TableEntry`)
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DieTableEntry {
    pub min: i32,
    pub max: i32,
    pub effects: Vec<EffectDef>,
}

/// What a triggered ability triggers on. "This" is the ability's source; "you", its controller.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "e", rename_all = "snake_case", deny_unknown_fields)]
pub enum Trigger {
    /// this enters (`EntersBattlefieldTriggeredAbility`)
    Enters,
    /// `StateTriggeredAbility`: checked when state-based actions run; fires once while not already on stack/pending
    State,
    /// this enters the battlefield from a graveyard (`EntersBattlefieldFromGraveyardTriggeredAbility`)
    EntersFromGraveyard {
        #[serde(default)]
        only_yours: bool,
    },
    /// the last defense counter was removed from this battle (`SiegeDefeatedTriggeredAbility`)
    SiegeDefeated,
    /// this becomes monstrous (`BecomesMonstrousSourceTriggeredAbility`, `BECOMES_MONSTROUS`)
    BecomesMonstrous,
    /// you foretell a card (`ForetellSourceControllerTriggeredAbility`)
    Foretell,
    /// this object moves from `from` zone to `to` zone (`ZoneChangeTriggeredAbility`)
    SourceZoneChange {
        from: String,
        to: String,
    },
    /// this creature attacks while saddled (`AttacksWhileSaddledTriggeredAbility`)
    AttacksWhileSaddled,
    /// you tap an untapped permanent matching `filter` (`TapUntappedPermanentTriggeredAbility`)
    YouTapUntappedPermanent {
        filter: Filter,
    },
    /// one or more cards are put into a library (`PutIntoLibraryOneOrMoreTriggeredAbility`)
    PutIntoLibrary {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        who: String,
    },
    /// this exploits a creature (`ExploitCreatureTriggeredAbility`, `EXPLOITED_CREATURE`): it triggers even when it
    /// sacrificed itself
    Exploits,
    /// a creature exploits a creature, any exploiter (a trigger handler's base, `ExploitedCreatureAnyTriggeredAbility`:
    /// Skull Skaab's "whenever a creature you control exploits a nontoken creature"): `entering` the exploiter,
    /// `sacrificed_permanent` the exploited; the handler's check says which
    ExploitsAny,
    /// this enters or transforms into this face (`TransformsOrEntersTriggeredAbility`)
    TransformsOrEnters,
    /// this is turned face up (`TurnedFaceUpSourceTriggeredAbility`, `TURNED_FACE_UP`)
    TurnedFaceUp,
    /// this enters face up or is turned face up (`EntersBattlefieldOrTurnedFaceUpTriggeredAbility`)
    EntersOrTurnedFaceUp,
    /// a permanent of the filter is turned face up (`TurnedFaceUpAllTriggeredAbility`): not while this is face down,
    /// unless it's this one
    TurnedFaceUpAll {
        filter: Filter,
        #[serde(default)]
        graveyard: bool,
    },
    /// this transforms into this face (`TransformIntoSourceTriggeredAbility`)
    TransformsInto,
    /// this creature mutates: a mutating spell merged with it (`MutatesSourceTriggeredAbility`, `CREATURE_MUTATED`)
    Mutates,
    /// this attacks (`AttacksTriggeredAbility`)
    Attacks,
    /// this attacks alone (`AttacksAloneSourceTriggeredAbility`)
    AttacksAlone,
    /// training: this attacks with a creature of greater power (`TrainingAbility`)
    Training,
    /// its controller taps this for mana (`TAPPED_FOR_MANA` of this, by a mana ability with a tap cost): a trigger
    /// that isn't a mana ability, so it goes on the stack (Zhur-Taa Druid)
    TappedForMana,
    /// this dies (`DiesSourceTriggeredAbility`)
    Dies,
    /// `PutIntoGraveFromBattlefieldSourceTriggeredAbility` with `onlyToControllerGraveyard = true`
    DiesOwner,
    /// `ModularAbility`: this dies with one or more +1/+1 counters on it (X = that count)
    ModularDies,
    /// `VanishingAbility`: the last time counter is removed from this permanent
    LastTimeCounterRemoved,
    /// `SquadAbility`: enters with squad_count > 0
    SquadEnters,
    /// `TheRingTemptsYouEffect`: the Ring tempts you
    TemptedByRing,
    /// `TheRingTemptsYouTriggeredAbility(Zone.GRAVEYARD, …)`
    TemptedByRingGraveyard,
    /// `TheRingTemptsYouChooseAnotherTriggeredAbility`: chose a Ring-bearer other than this
    TemptedByRingChooseAnother,
    /// `WonCoinFlipControllerTriggeredAbility`: you win a coin flip
    WonCoinFlip,
    /// `UnattachedTriggeredAbility`: this permanent becomes unattached from a permanent
    Unattached,
    /// `CounterRemovedFromSourceWhileExiledTriggeredAbility`: a counter of `counter` is removed from this while exiled
    CounterRemovedWhileExiled {
        counter: String,
    },
    /// `PlayerImpl.chooseRingBearer`: a creature is chosen as your Ring-bearer
    RingBearerChosen,
    /// `DethroneAbility`: attacks the player with the most life or tied for most life
    Dethrone,
    /// `GraftAbility`: another creature enters while this has a +1/+1 counter
    GraftEnters,
    /// dies, if it was a creature (the Enduring cycle's `EnduringGlimmerTriggeredAbility`)
    DiesIfCreature,
    EntersOrDies,
    /// an opponent casts a spell during your turn, or this dies (Voice of Resurgence's `OrTriggeredAbility`)
    OpponentCastsOnYourTurnOrDies,
    EntersOrAttacks,
    /// a permanent of the filter enters (`EntersBattlefieldAllTriggeredAbility`, `…ControlledTriggeredAbility`,
    /// landfall)
    EntersAll {
        filter: Filter,
        /// this too, whatever the filter ("this or another")
        #[serde(default)]
        include_self: bool,
        /// it triggers from its owner's graveyard instead of the battlefield (Bloodghast)
        #[serde(default)]
        graveyard: bool,
        /// "one or more": once for permanents entering together, after their other triggers (`ZONE_CHANGE_BATCH`)
        #[serde(default)]
        batch: bool,
    },
    /// a creature of the filter attacks (`AttacksCreatureYouControlTriggeredAbility`); with a target pointer, at it
    AttacksAll {
        filter: Filter,
        /// with a player target pointer: at the attacker's controller rather than the defending player
        #[serde(default)]
        attacker_controller: bool,
    },
    /// a creature of the filter attacks alone (`AttacksAloneControlledTriggeredAbility`, at `ATTACKER_DECLARED`);
    /// with a target pointer, at it
    AttacksAloneAll {
        filter: Filter,
        /// "attacks a player alone" (`AttacksPlayerAloneControlledTriggeredAbility`): the only attacker attacking that
        /// player, others may attack planeswalkers or battles
        #[serde(default)]
        player: bool,
    },
    /// the creature this is attached to attacks (`AttacksAttachedTriggeredAbility`); with a target pointer, at it
    AttacksAttached,
    /// this attacks (`ATTACKER_DECLARED`) or blocks (`CREATURE_BLOCKS`) (`AttacksOrBlocksTriggeredAbility`)
    AttacksOrBlocks,
    /// the creature this is attached to attacks or blocks (`AttacksOrBlocksAttachedTriggeredAbility`)
    AttacksOrBlocksAttached,
    /// this attacks, as its own `ATTACKER_DECLARED` event, in the attackers' order (`PackTacticsAbility`)
    AttackerDeclared,
    /// this or the creature it's attached to attacks (`ATTACKER_DECLARED`; a trigger handler's base,
    /// `AttacksThisOrAttachedTriggeredAbility`: Spiteful Returned's, a bestow creature's "{this} or enchanted creature")
    AttacksThisOrAttached,
    /// one or more creatures attack you, the player (`DEFENDER_ATTACKED` at you; a trigger handler's base,
    /// `AttacksYouTriggeredAbility`: Sabotage Strategist's): a target pointer at those creatures
    AttacksYou,
    /// this blocks (`BlocksSourceTriggeredAbility`, `CREATURE_BLOCKS`)
    Blocks,
    /// a creature of the filter blocks (`BlocksAllTriggeredAbility`); with a target pointer, at it, or at its
    /// controller
    BlocksAll {
        filter: Filter,
    },
    /// this becomes blocked (`BecomesBlockedSourceTriggeredAbility`, `CREATURE_BLOCKED`); with a player target
    /// pointer, at the defending player
    BecomesBlocked,
    /// the creature this Aura/Equipment is attached to becomes blocked (`BecomesBlockedAttachedTriggeredAbility`)
    BecomesBlockedAttached,
    /// this attacks and isn't blocked (`AttacksAndIsNotBlockedTriggeredAbility`, `UNBLOCKED_ATTACKER`); with a player
    /// target pointer, at the defending player
    AttacksUnblocked,
    /// this blocks or becomes blocked (`BlocksOrBlockedSourceTriggeredAbility`: `CREATURE_BLOCKS` or
    /// `CREATURE_BLOCKED`, once each)
    BlocksOrBecomesBlocked,
    /// this blocks or becomes blocked by one or more matching creatures (`BlocksOrBecomesBlockedByOneOrMoreTriggeredAbility`)
    BlocksOrBecomesBlockedByOneOrMore {
        filter: Filter,
    },
    /// a creature of the filter becomes blocked (`BecomesBlockedAllTriggeredAbility`); with a target pointer, at it
    BecomesBlockedAll {
        filter: Filter,
    },
    /// one or more creatures you control fight or become blocked (Neyith of the Dire Hunt)
    FightOrBecomesBlocked,
    /// `BLOCKER_DECLARED`, once for each blocker and attacker it blocks: this blocks a creature of the filter
    /// (`blocks`, `BlocksCreatureTriggeredAbility`) or is blocked by one (`blocked`,
    /// `BecomesBlockedByCreatureTriggeredAbility`); its target is that other creature
    BlockerDeclared {
        filter: Filter,
        #[serde(default)]
        blocks: bool,
        #[serde(default)]
        blocked: bool,
    },
    /// `who` ("you", "opponent") discards a card of the filter (`DISCARDED_CARD`); with a player target pointer, at
    /// that player
    Discards {
        who: String,
        #[serde(default)]
        filter: Filter,
    },
    /// a card of the filter is put into `who`'s graveyard from anywhere (`PutCardIntoGraveFromAnywhereAllTriggeredAbility`)
    PutIntoGraveyardAll {
        #[serde(default)]
        filter: Filter,
        who: String,
        #[serde(default)]
        include_tokens: bool,
    },
    /// while this card is in `zone` ("graveyard" or "exile"), a card of `filter` is put into `who`'s graveyard from anywhere
    PutIntoGraveyardAllInZone {
        #[serde(default)]
        filter: Filter,
        who: String,
        zone: String,
    },
    /// you discard one or more cards of the filter (`DiscardOneOrMoreCardsTriggeredAbility`, `DISCARDED_CARDS`): X is
    /// how many
    DiscardsOneOrMore {
        #[serde(default)]
        filter: Filter,
        /// any player, not only you (Tinybones, Pocket Nuisance's "whenever a player discards one or more cards")
        #[serde(default)]
        any_player: bool,
    },
    /// the creature this is attached to deals (combat) damage to a player of `who` ("you", "opponent", "any")
    /// (`DealsDamageToAPlayerAttachedTriggeredAbility`); with a target pointer, at that player; the damage is its X
    AttachedDealsDamageToPlayer {
        #[serde(default)]
        only_combat: bool,
        who: String,
        /// this too, when it deals the damage itself (Thassa's Emissary: "this creature or enchanted creature")
        #[serde(default)]
        or_this: bool,
    },
    /// one or more permanents of the filter you control deal (combat) damage to a player, once for each player's
    /// batch (`OneOrMoreDamagePlayerTriggeredAbility`); with a target pointer, at that player; the total is its X
    DamagePlayerBatch {
        filter: Filter,
        #[serde(default)]
        only_combat: bool,
        /// it triggers from its owner's graveyard instead of the battlefield (`Zone.GRAVEYARD`: Pyrewild Shaman)
        #[serde(default)]
        graveyard: bool,
    },
    /// an opponent is dealt noncombat damage, once for each player's batch
    /// (`OpponentDealtNoncombatDamageTriggeredAbility`); X is the batch's damage
    OpponentDealtNoncombatDamageBatch,
    /// any of `ts` (`OrTriggeredAbility`): it triggers once for an event that any of them triggers on
    Or {
        ts: Vec<Trigger>,
    },
    /// a permanent matching `filter` deals damage (or combat damage when `only_combat`) to you
    /// (`DealsDamageToYouAllTriggeredAbility`)
    DealsDamageToYouAll {
        filter: Filter,
        #[serde(default)]
        only_combat: bool,
    },
    /// you cycle a card (`CycleControllerTriggeredAbility`, `ACTIVATED_ABILITY`)
    YouCycle,
    /// any player cycles a card (`CycleAllTriggeredAbility`, `ACTIVATED_ABILITY`)
    AnyCycle,
    /// a spell or ability an opponent controls causes you to discard this card (`DiscardedByOpponentTriggeredAbility`)
    DiscardedByOpponent,
    /// any player taps a permanent matching `filter` for mana (`TapForManaAllTriggeredAbility`, `TAPPED_FOR_MANA`)
    TapForManaAll {
        filter: Filter,
    },
    /// this spell is cast any time a sorcery couldn't have been cast (`SacrificeIfCastAtInstantTimeTriggeredAbility`)
    SacrificeIfCastAtInstantTime,
    /// beginning of the next cleanup step (`AtTheBeginOfNextCleanupDelayedTriggeredAbility`, `CLEANUP_STEP_PRE`)
    CleanupStepPre,
    /// your first spell during each opponent's turn (`FirstSpellOpponentsTurnTriggeredAbility`)
    FirstSpellOpponentsTurn,
    /// this enters untapped (`EntersBattlefieldUntappedTriggeredAbility`)
    EntersUntapped,
    /// you scry or surveil (`ScryOrSurveilTriggeredAbility`, `SCRIED`/`SURVEILED`): X is the amount
    YouScryOrSurveil,
    /// you enter this room of the dungeon (`RoomTriggeredAbility`, `ROOM_ENTERED`): a dungeon's own, by the room's
    /// index in its rooms
    RoomEntered {
        room: usize,
    },
    /// you complete a dungeon (`CompletedDungeonTriggeredAbility`, `DUNGEON_COMPLETED`), from the battlefield or, for
    /// Dungeon Crawler, its owner's graveyard
    CompletedDungeon {
        #[serde(default)]
        graveyard: bool,
    },
    /// one or more cards of the filter leave your graveyard (`CardsLeaveGraveyardTriggeredAbility`, once for each
    /// `ZONE_CHANGE_BATCH`)
    CardsLeaveGraveyard {
        #[serde(default)]
        filter: Filter,
    },
    /// `who` casts or copies a spell of the filter (`MagecraftAbility`)
    SpellCastOrCopied {
        filter: Filter,
        who: String,
    },
    /// `who` plays a land or casts a non-copy spell (`PlayCardTriggeredAbility`)
    PlayCard {
        who: String,
    },
    /// you (or `who`: "opponent", "any" player) attack with `min` or more creatures of the filter
    /// (`AttacksWithCreaturesTriggeredAbility`; Aurelia, the Law Above's and Mangara, the Diplomat's `DECLARED_ATTACKERS`)
    AttacksWith {
        min: usize,
        filter: Filter,
        #[serde(default)]
        who: String,
        /// from its card in its owner's graveyard (`Zone.GRAVEYARD`: Warcry Phoenix)
        #[serde(default)]
        graveyard: bool,
        /// also triggers from the command zone (`Zone.ALL`: Sidar Jabari of Zhalfir eminence)
        #[serde(default)]
        command_zone: bool,
    },
    /// you attack a player with `min` or more creatures of the filter (`AttacksPlayerWithCreaturesTriggeredAbility`,
    /// `DEFENDER_ATTACKED`: a planeswalker attacked doesn't count)
    AttacksPlayerWith {
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default)]
        only_opponents: bool,
    },
    /// this leaves the battlefield
    LeavesBattlefield,
    /// heroic: you cast a spell that targets this (`HeroicAbility`)
    SpellCastTargetingThis,
    /// this becomes the target of a spell of the filter (`BecomesTargetSourceTriggeredAbility`); with a target
    /// pointer, at that spell's controller
    BecomesTargetOfSpell {
        filter: Filter,
        /// a `FilterStackObject`: an ability's targets count too
        #[serde(default)]
        abilities: bool,
        /// `SetTargetPointer.SPELL`: its effects point at that spell
        #[serde(default)]
        at_spell: bool,
        /// `BecomesTargetSourceFirstTimeTriggeredAbility`: only the first time each turn
        #[serde(default)]
        first_time: bool,
    },
    /// `AttacksOpponentWithMostLifeTriggeredAbility`: this creature attacks a player with the most life
    AttacksOpponentWithMostLife,
    /// `AttackedByCreatureTriggeredAbility`: a creature matching `filter` attacks you
    AttackedByCreature {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        attacker_controller: bool,
    },
    /// `EnchantedPlayerAttackedTriggeredAbility`: enchanted player is attacked
    EnchantedPlayerAttacked,
    /// `YoureDealtDamageTriggeredAbility`: you're dealt a batch of damage
    YouDealtDamage,
    /// a permanent of `target` becomes the target of a spell (or, with `abilities`, an ability) of `filter`
    /// (`BecomesTargetAnyTriggeredAbility`), once for each such permanent; `at` is what its effects point at:
    /// "permanent", "player" (the targeting object's controller), "spell" or "none"
    BecomesTargetAny {
        target: Filter,
        filter: Filter,
        #[serde(default)]
        abilities: bool,
        at: String,
        /// a player targeted counts too: "you" or "any" (Leyline of Combustion's "you and/or a permanent you
        /// control", Loki's "a player or permanent")
        #[serde(default)]
        players: String,
        /// only when a player is targeted, never a permanent (`BecomesTargetControllerTriggeredAbility`)
        #[serde(default)]
        player_only: bool,
        /// a spell doesn't count, only an ability (Loki)
        #[serde(default)]
        no_spells: bool,
        /// once for the targeting object, however many of its targets match (Leyline of Combustion)
        #[serde(default)]
        once: bool,
        /// the permanent this is attached to, whatever `target` says (`BecomesTargetAttachedTriggeredAbility`)
        #[serde(default)]
        attached: bool,
    },
    /// `who` casts their second spell this turn
    CastSecondSpell {
        who: String,
    },
    /// this enters, and at the beginning of your upkeep (`OrTriggeredAbility`)
    EntersOrUpkeep,
    /// this Class becomes level `n`
    ClassLevel {
        n: u32,
    },
    /// you unlock this door, the left or the right (`UnlockThisDoorTriggeredAbility`)
    DoorUnlocked {
        left: bool,
    },
    /// "whenever one or more cards (permanents) of the filter are put from `from` into `to`" (a card's own
    /// `BatchTriggeredAbility<ZoneChangeEvent>` on `ZONE_CHANGE_BATCH`, `ZoneChangeBatchTriggeredAbility` in a
    /// handler's base): once for the batch, after its other triggers. Zones are "library", "hand", "battlefield",
    /// "graveyard", "exile", "stack"; empty is any. `who` ("you", "opponent", "any") is the owner of a card, the
    /// controller of a permanent. `cards` is Java's `game.getCard`: tokens don't count, and the card is checked
    /// where it went; otherwise the permanent is (as it last was on the battlefield, for one that left). Its target
    /// pointer (with no targets of its own) is every object that moved, as it is now; X is how many.
    ZoneBatch {
        #[serde(default)]
        from: String,
        #[serde(default)]
        to: String,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        who: String,
        #[serde(default)]
        cards: bool,
        /// not into a graveyard (`OneOrMoreLeaveWithoutDyingTriggeredAbility`)
        #[serde(default)]
        not_dying: bool,
        /// not played as a land (`DeepGnomeTerramancerTriggeredAbility`)
        #[serde(default)]
        not_played_land: bool,
    },
    /// you commit a crime: a spell or ability of yours targets an opponent, something of theirs or a card in their
    /// graveyard (`CommittedCrimeTriggeredAbility`)
    CommittedCrime {
        /// it triggers from its owner's graveyard instead of the battlefield (Forsaken Miner)
        #[serde(default)]
        graveyard: bool,
    },
    /// valiant: this becomes the target of a spell or ability you control for the first time each turn
    Valiant,
    /// you forage (`ForageTriggeredAbility`)
    Forage,
    /// you collect evidence (`CollectEvidenceTriggeredAbility`, the `EVIDENCE_COLLECTED` event)
    CollectEvidence,
    /// this card was discarded into exile by its madness (`MadnessTriggeredAbility`, from exile)
    MadnessExiled,
    /// this card is put into a graveyard from `from` ("library": `PutIntoGraveFromLibrarySourceTriggeredAbility`;
    /// empty, from anywhere: `PutIntoGraveFromAnywhereSourceTriggeredAbility`). It triggers from the graveyard, as
    /// the card it is there.
    PutIntoGraveyardSource {
        #[serde(default)]
        from: String,
    },
    /// this card becomes plotted (`BecomesPlottedSourceTriggeredAbility`, from exile: `BECOME_PLOTTED`)
    BecomesPlotted,
    /// this enters or leaves the battlefield (`EntersBattlefieldOrLeavesSourceTriggeredAbility`)
    EntersOrLeaves,
    /// you spend your `n`th total mana on spells this turn (`ExpendTriggeredAbility`)
    Expend {
        n: u32,
    },
    /// a player (`who`) sacrifices a permanent of the filter (`SacrificePermanentTriggeredAbility`)
    Sacrificed {
        filter: Filter,
        who: String,
        /// from its card in its owner's graveyard (`Zone.GRAVEYARD`: Curious Cadaver)
        #[serde(default)]
        graveyard: bool,
        /// `SetTargetPointer.PERMANENT`: points at the sacrificed card in its new zone (It That Betrays)
        #[serde(default)]
        to_permanent: bool,
    },
    /// `SacrificeOneOrMorePermanentsTriggeredAbility`: once for the permanents sacrificed together, from the batch
    /// event (after what triggers on each sacrifice and on them leaving)
    /// Ketramose: one or more cards put into exile from graveyards and/or the battlefield during your turn (once a batch)
    ExiledFromGraveyardOrBattlefieldBatch,
    /// "when you cast this spell" (`CastSourceTriggeredAbility`); `replicated`: only when its replicate cost was paid;
    /// `conspired`: only when its conspire cost was paid
    CastThis {
        #[serde(default)]
        replicated: bool,
        #[serde(default)]
        conspired: bool,
    },
    SacrificedBatch {
        filter: Filter,
        who: String,
    },
    /// `who` ("you", "opponent") draws a card; with a target pointer, at that player
    Draws {
        who: String,
    },
    /// this is dealt damage (`DealtDamageToSourceTriggeredAbility`: once for each batch, with the damage as X)
    DealtDamage,
    /// the permanent this is attached to is dealt damage (`DealtDamageAttachedTriggeredAbility`: once for each of its
    /// batches, X the damage); a target pointer is that permanent, a player pointer this one's controller
    DealtDamageAttached,
    /// a source deals damage to a permanent, each `DAMAGED_PERMANENT` event, X the damage (`combat`: combat damage
    /// only). `of` says whose: "to_this", any source to this (`SourceDealsDamageToThisTriggeredAbility`, its player
    /// pointer the source's controller); "this_to", this to a permanent of `filter`
    /// (`DealsDamageToACreatureTriggeredAbility`); "attached_to", the permanent this is attached to, to one of
    /// `filter` (Giant's Skewer); "to_you", a source an opponent controls to you, and "to_you_or_yours", to you or a
    /// permanent of `filter` you control (`SourceDealsDamageToYouTriggeredAbility`, `DAMAGED_PLAYER` too, its player
    /// pointer the source's controller); "to_you_any", any source to you (`DAMAGED_PLAYER`: Azor's Elocutors);
    /// "source_to", a source of `source_filter` to a permanent of `filter` (Hooded Blightfang's "a creature you
    /// control with deathtouch deals damage to a planeswalker"). A target pointer is the damaged permanent.
    DamagedPermanent {
        of: String,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        combat: bool,
        #[serde(default)]
        source_filter: Filter,
        #[serde(default)]
        target_source: bool,
    },
    /// one or more cards matching `filter` are milled (`OneOrMoreMilledTriggeredAbility`)
    OneOrMoreMilled {
        filter: Filter,
        #[serde(default)]
        who: String,
    },
    /// you draw your `n`th card this turn (`DrawNthCardTriggeredAbility`); `who` another `TargetController`
    /// ("opponent": an opponent draws their `n`th card, "any": a player does)
    DrawsNth {
        n: u32,
        #[serde(default)]
        who: Option<String>,
        /// it triggers from its owner's graveyard instead of the battlefield (`Zone.GRAVEYARD`: Wolfbat)
        #[serde(default)]
        graveyard: bool,
    },
    /// this, or with `filter` a permanent of it, deals damage (`DAMAGED_BATCH_BY_SOURCE`: once for each source's
    /// batch, X the batch's damage); `DealsDamageSourceTriggeredAbility`, `DealsCombatDamageTriggeredAbility` and
    /// `DealsDamageToAnyTriggeredAbility`. A pointer is the source, or with a player pointer its controller
    DealsDamage {
        #[serde(default)]
        filter: Option<Filter>,
        #[serde(default)]
        only_combat: bool,
    },
    /// this deals damage to an opponent (`only_combat`: combat damage), or to any player with `any`
    /// (`DealsDamageToAPlayerTriggeredAbility`)
    /// a source you control deals noncombat damage to an opponent, each time (X the damage;
    /// `SourceDealsNoncombatDamageToOpponentTriggeredAbility`)
    SourceDealsNoncombatDamageToOpponent,
    /// a source deals damage to a player, each `DAMAGED_PLAYER` event (a trigger handler's base,
    /// `DamagedPlayerTriggeredAbility`: Syr Carah's "this or an instant or sorcery spell you control deals damage to a
    /// player"): X the damage, `entering` the source, a target pointer at the player; the handler's check says which
    DamagedPlayer,
    DealsDamageToOpponent {
        #[serde(default)]
        only_combat: bool,
        #[serde(default)]
        any: bool,
    },
    /// the permanent this is attached to is put into a graveyard from the battlefield; its target is that card
    DiesAttached {
        /// no target pointer (`SetTargetPointer.NONE`): its target isn't the card
        #[serde(default)]
        no_card: bool,
    },
    /// a permanent of the filter leaves the battlefield; the trigger's X is the +1/+1 counters it had (The Ooze)
    LeavesAll {
        filter: Filter,
        /// only to its owner's hand (`ZoneChangeAllTriggeredAbility(…, Zone.BATTLEFIELD, Zone.HAND, …)`: Tameshi)
        #[serde(default)]
        to_hand: bool,
    },
    /// a permanent of the filter dies; with `include_self`, this too when it matches
    DiesAll {
        filter: Filter,
        #[serde(default)]
        include_self: bool,
        /// this triggers it whatever the filter says (`DiesThisOrAnotherTriggeredAbility`)
        #[serde(default)]
        this_unfiltered: bool,
        /// from its card in its owner's graveyard, another creature dying (`Zone.GRAVEYARD`: Furious Forebear)
        #[serde(default)]
        graveyard: bool,
        /// "one or more": once for permanents dying together, after their other triggers (`DiesOneOrMoreTriggeredAbility`,
        /// `ZONE_CHANGE_BATCH`)
        #[serde(default)]
        batch: bool,
        /// `PutIntoGraveFromBattlefieldAllTriggeredAbility` with `onlyToControllerGraveyard`
        #[serde(default)]
        only_to_controller_graveyard: bool,
    },
    /// at the beginning of `step` ("upkeep", "combat", "end") of `who`'s turn: "you", "opponent" or "any"
    StepBegins {
        step: String,
        who: String,
        /// it triggers from its owner's graveyard instead of the battlefield
        #[serde(default)]
        graveyard: bool,
        /// it triggers from exile, while the card is suspended (`SuspendUpkeepAbility`)
        #[serde(default)]
        suspended: bool,
        /// it triggers from the command zone only (Oloro, Ageless Ascetic; emblems)
        #[serde(default)]
        command: bool,
    },
    /// the last time counter was removed from this suspended card in exile (`SuspendPlayCardAbility`)
    SuspendLastCounter,
    /// the last repair counter was removed from this card in your graveyard (`RepairAbility`)
    RepairLastCounter,
    /// you gain life (`GainLifeControllerTriggeredAbility`)
    YouGainLife,
    /// day becomes night or night becomes day (`BecomesDayOrNightTriggeredAbility`)
    DayNightChanges,
    /// `who` ("you", "opponent", "any") loses life (`LoseLifeTriggeredAbility`); the life lost is its X
    LosesLife {
        who: String,
        /// only the first time each turn they lose life (`LoseLifeFirstTimeEachTurnTriggeredAbility`)
        #[serde(default)]
        first_time: bool,
    },
    /// one or more `counter` counters are put on this (Exemplar of Light)
    CountersAddedSource {
        counter: String,
    },
    /// a `counter` counter is put on this, once for each counter (Fathom Mage's `COUNTER_ADDED`); with a
    /// `threshold`, only for the counter that makes it that many ("when the twelfth hour counter is put on this":
    /// Midnight Clock)
    CounterAddedSource {
        counter: String,
        #[serde(default)]
        threshold: i32,
    },
    /// a state trigger: this has `n` or more `counter` counters (Mazemind Tome)
    SourceCountersAtLeast {
        counter: String,
        n: i32,
    },
    /// a state trigger: the number of permanents of the filter its controller controls compares with `n`
    /// (`ControlsPermanentsControllerTriggeredAbility`: "when you control no Islands")
    ControlsPermanents {
        filter: Filter,
        cmp: Cmp,
        n: i32,
    },
    /// you gain life for the first time each turn (`GainLifeFirstTimeTriggeredAbility`)
    YouGainLifeFirstTime {
        /// it triggers from its owner's graveyard instead of the battlefield (`Zone.GRAVEYARD`: Deathless Knight)
        #[serde(default)]
        graveyard: bool,
    },
    /// `who` ("you", "opponent", "any") casts a spell of the filter (`SpellCastControllerTriggeredAbility`, prowess)
    SpellCast {
        filter: Filter,
        who: String,
        #[serde(default)]
        from_exile: bool,
    },
    /// `SpellCastControllerTriggeredAbility(Zone.GRAVEYARD, …)`: while this card is in a graveyard, `who` casts a
    /// spell of the filter
    SpellCastInGraveyard {
        filter: Filter,
        who: String,
    },
    /// this card is cycled (`CycleTriggeredAbility`); its X is the cycling's
    Cycled,
    /// evolve: a creature you control enters with greater power or toughness than this one
    Evolve,
    /// this evolves: its evolve ability put a +1/+1 counter on it (`EVOLVED_CREATURE` of its source: Renegade Krasis)
    Evolved,
    /// this becomes exerted (`BecomesExertSourceTriggeredAbility`)
    Exerted,
    /// you exert a creature (`ExertCreatureControllerTriggeredAbility`: Vizier of the True)
    ExertedCreatureYou,
    /// this crews a Vehicle (`CrewsVehicleSourceTriggeredAbility`); its target is the Vehicle. With `mounts`, saddling
    /// a Mount too (`SADDLED_MOUNT`); with `main_phase`, only during its controller's main phase (Canyon Vaulter)
    CrewsVehicle {
        #[serde(default)]
        mounts: bool,
        #[serde(default)]
        main_phase: bool,
    },
    /// this becomes tapped (`BecomesTappedSourceTriggeredAbility`)
    BecomesTapped,
    /// a permanent of the filter becomes tapped (`BecomesTappedTriggeredAbility`); `not_attacking`: unless it
    /// becomes tapped as it's declared as an attacker (`TappedNotAttackingTriggeredAbility`, the `TAPPED` event's
    /// flag: Verity Circle)
    BecomesTappedAll {
        filter: Filter,
        #[serde(default)]
        not_attacking: bool,
    },
    /// the permanent this is attached to becomes tapped (`BecomesTappedAttachedTriggeredAbility`); a target pointer is
    /// that permanent
    BecomesTappedAttached,
    /// this is dealt combat damage (`DealtCombatDamageToSourceTriggeredAbility`, once for each batch, X the damage)
    DealtCombatDamage,
    /// a spell of the filter you control deals damage (`SpellControlledDealsDamageTriggeredAbility`, once for each
    /// spell's `DAMAGED_BATCH_BY_SOURCE`, X the damage)
    SpellDealsDamage {
        filter: Filter,
    },
    /// the creature this is attached to deals (combat) damage (`DealsCombatDamageEquippedTriggeredAbility`,
    /// `DealsDamageAttachedTriggeredAbility`: once for each of its batches, X the damage)
    AttachedDealsDamage {
        #[serde(default)]
        only_combat: bool,
    },
    /// this deals (combat) damage to one or more creatures (`DealsDamageToOneOrMoreCreaturesTriggeredAbility`)
    DealsDamageToCreatures {
        #[serde(default)]
        only_combat: bool,
    },
    /// an opponent gains life (`PunishingFireTriggeredAbility`, `KavuPredatorTriggeredAbility`)
    OpponentGainsLife {
        #[serde(default)]
        graveyard: bool,
    },
    /// any player gains life (`FalseCureTriggeredAbility`)
    AnyPlayerGainsLife,
    /// any permanent becomes untapped (`MesmericOrbTriggeredAbility`); target pointer is that permanent's controller
    BecomesUntappedAny,
    /// any player activates a non-mana ability (`BurningTreeShamanTriggeredAbility`); target pointer is that player
    PlayerActivatesNonManaAbility,
    /// an opponent searches their own library (`ArchivistOfOghmaTriggeredAbility`)
    OpponentSearchesOwnLibrary,
    /// this enters the battlefield OR a permanent matching `filter` attacks (`MarchFromTheBlackGateTriggeredAbility`)
    EntersOrFilterAttacks {
        filter: Filter,
    },
    /// a permanent matching `filter` transforms or enters transformed (`CorruptionOfTowashiTriggeredAbility`)
    TransformsOrEntersTransformed {
        filter: Filter,
    },
    /// you clash (`SylvanEchoesTriggeredAbility`, `EntanglingTrapTriggeredAbility`); X is 1 if won else 0
    Clashed {
        #[serde(default)]
        only_won: bool,
    },
    /// a permanent matching `filter` is exiled from the battlefield (`SoulherderTriggeredAbility`)
    ExiledFromBattlefield {
        filter: Filter,
    },
    /// delayed trigger (`SpiritualizeTriggeredAbility`): the targeted creature deals damage (batch); X is damage dealt
    TargetCreatureDealsDamage,
    /// a permanent of the filter is dealt damage (`DealtDamageAnyTriggeredAbility`, once for each permanent's
    /// `DAMAGED_BATCH_FOR_ONE_PERMANENT`, X the damage); `at`: its effects point at "permanent", its "player"
    /// (controller), or "none"
    DealtDamageAny {
        filter: Filter,
        at: String,
    },
    /// you're dealt combat damage (`DAMAGED_BATCH_FOR_ONE_PLAYER` with any of it combat damage: Swarmborn Giant,
    /// Contested Game Ball), once for each batch
    YouDealtCombatDamage,
    /// a permanent of the filter transforms (`TRANSFORMED`, the permanent as it is now: Norn's Inquisitor's "a
    /// permanent you control transforms into a Phyrexian"); `attached`: the permanent this is attached to instead
    /// (Neglected Heirloom's "when equipped creature transforms")
    TransformsAny {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        attached: bool,
    },
    /// one or more permanents of the filter become tapped (`BecomesTappedOneOrMoreTriggeredAbility`,
    /// `TAPPED_BATCH`): once for the batch, after its other triggers
    BecomesTappedBatch {
        filter: Filter,
    },
    /// this deals combat damage to a player
    CombatDamageToPlayer,
    /// this deals combat damage to a player or planeswalker (`DealsCombatDamageToAPlayerOrPlaneswalkerTriggeredAbility`)
    CombatDamageToPlayerOrPlaneswalker,
    /// this deals combat damage to a player or battle (`DealsCombatDamageToAPlayerOrBattleTriggeredAbility`), X the
    /// damage
    CombatDamageToPlayerOrBattle,
    /// a permanent of the filter deals combat damage to a player (`DealsDamageToAPlayerAllTriggeredAbility`): `who`
    /// is whose (empty: any player); a player pointer is the permanent's controller, or the damaged player when
    /// `damaged`
    CombatDamageToPlayerAll {
        filter: Filter,
        #[serde(default)]
        who: String,
        #[serde(default)]
        damaged: bool,
    },
    /// one or more opponents are dealt noncombat damage (Master of Barbs)
    OpponentsDealtNoncombatDamage,
    /// another permanent you control enters or dies, if its power is greater than this one's (Pelt Collector)
    PeltCollector,
    /// from its owner's graveyard: an opponent is dealt damage by a red instant or sorcery spell or a red
    /// planeswalker's ability (Chandra's Phoenix: `DAMAGED_PLAYER` whose source is on the stack)
    ChandrasPhoenix,
    /// another creature dies, a creature card is put into a graveyard from anywhere other than the battlefield, or a
    /// creature card leaves your graveyard (Syr Konrad, the Grim: one `ZONE_CHANGE` each)
    SyrKonrad,
    /// a card of the filter you own leaves your graveyard, only during your turn if `your_turn` (one `ZONE_CHANGE`
    /// each: a card's own trigger class, Along the Crooked Way, Murktide Regent, Kishla Skimmer)
    CardLeavesYourGraveyard {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        your_turn: bool,
    },
    /// a player plays a land (`LAND_PLAYED`, `PlayLandOrCastSpellTriggeredAbility`, `CemeteryProtectorTriggeredAbility`)
    LandPlayed {
        #[serde(default)]
        who: String,
        #[serde(default)]
        from_exile: bool,
    },
    /// a player plays a nonbasic land (`LAND_PLAYED`, `HiddenHerdAbility`)
    NonbasicLandPlayed {
        #[serde(default)]
        who: String,
    },
    /// `Fastbond` (`PlayALandTriggeredAbility`): whenever you play a land, if it wasn't the first land you played this turn
    NonFirstLandPlayed,
    /// an opponent draws a card except the first one in each of their draw steps (`Orcish Bowmasters`)
    OpponentDrawsExtra,
    /// a player rolls a numerical die (`DIE_ROLLED`), setting `t.x = result`
    DieRolled {
        #[serde(default)]
        who: String,
        #[serde(default)]
        sides: Option<i32>,
        #[serde(default)]
        min_result: Option<i32>,
        #[serde(default)]
        max_result: Option<i32>,
        #[serde(default)]
        natural_exact: Option<i32>,
        #[serde(default)]
        natural_max: bool,
        #[serde(default)]
        graveyard: bool,
    },
    /// a spell you cast is countered (`COUNTERED`: `Multani's Presence`)
    YourSpellCountered,
    /// a counter of `counter` is removed from this permanent (`COUNTER_REMOVED`: `Orcish Mine`, `Protean Hydra`)
    CounterRemovedSource {
        counter: String,
        #[serde(default)]
        last: bool,
    },
    /// a counter of `counter` is removed from a card in your graveyard (`COUNTER_REMOVED`: `AAT-1`)
    CounterRemovedGraveyard {
        counter: String,
        #[serde(default)]
        creature: bool,
    },
    /// a player loses control of a permanent (`LOST_CONTROL`: `Zidane, Tantalus Thief`)
    LostControl {
        #[serde(default)]
        to_opponent: bool,
    },
    /// a player shuffles their library (`LIBRARY_SHUFFLED`: `Cosi's Trickster`, `Psychogenic Probe`)
    LibraryShuffled {
        #[serde(default)]
        who: String,
    },
    /// your commander is put into the command zone from anywhere (`Myth Unbound`)
    CommanderPutIntoCommandZone,
    /// you cast a spell matching `filter` using mana produced by this permanent (`CastSpellPaidBySourceTriggeredAbility`)
    CastSpellPaidBySource {
        #[serde(default)]
        filter: Filter,
    },
    /// a permanent you control becomes untapped (`BecomesUntappedControlledPermanentTriggeredAbility`: `Wake Thrasher`)
    BecomesUntappedControlled,
    /// players finish voting (`FinishVotingTriggeredAbility`: `Erestor of the Council`, `Grudge Keeper`, `Model of Unity`)
    FinishVoting,
    /// a player attacks (`PlayerAttacksTriggeredAbility`: `Norn's Decree`)
    PlayerAttacks,
    /// a player other than `{this}`'s owner controls it (`LoseControlTriggeredAbility`: `Bronze Bombshell`)
    ControlledByNonOwner,
    /// one or more creatures block (`BlocksTriggeredAbility`: `Tide of War`)
    OneOrMoreBlock,
    /// you roll one or more dice (`OneOrMoreDiceRolledTriggeredAbility`)
    OneOrMoreDiceRolled {
        #[serde(default)]
        who: String,
    },
    /// a Vehicle becomes crewed (`VEHICLE_CREWED`)
    BecomesCrewed,
    /// an Aura or Equipment becomes attached to a permanent (`ATTACHED`)
    Attached {
        #[serde(default)]
        who: String,
        #[serde(default)]
        source_only: bool,
    },
    /// a creature you control connives (`CreatureConnivesTriggeredAbility`)
    CreatureConnives,
    /// a creature dealt damage by the attached permanent this turn dies (`DealtDamageAttachedAndDiedTriggeredAbility`)
    DealtDamageAttachedAndDied {
        filter: Filter,
        #[serde(default)]
        target_creature: bool,
    },
    /// an Aura becomes attached to this permanent (`AuraAttachedTriggeredAbility`)
    AuraAttached,
    /// `who` becomes the monarch (`BecomesMonarchSourceControllerTriggeredAbility`)
    BecomesMonarch {
        #[serde(default)]
        who: String,
    },
    /// attached creature blocks (`BlocksAttachedTriggeredAbility`); with `target_blocked`, points at each blocked attacker
    BlocksAttached {
        #[serde(default)]
        target_blocked: bool,
    },
    /// attached creature blocks or becomes blocked (`BlocksOrBlockedAttachedTriggeredAbility`,
    /// `BlocksOrBlockedByCreatureAttachedTriggeredAbility`); with `target_other`, points at each blocking/blocked creature
    BlocksOrBlockedAttached {
        #[serde(default)]
        target_other: bool,
    },
    /// a permanent matching `filter` attacks and isn't blocked (`AttacksAndIsNotBlockedAllTriggeredAbility`)
    AttacksUnblockedAll {
        filter: Filter,
        #[serde(default)]
        exiled: bool,
    },
    /// while this card is exiled, `who` casts a spell of the filter (`SpellCastOpponentTriggeredAbility(Zone.EXILED, ...)`)
    SpellCastInExile {
        filter: Filter,
        who: String,
    },
    /// while this card is in a graveyard, a permanent of the filter deals combat damage to a player
    CombatDamageToPlayerAllInGraveyard {
        filter: Filter,
    },
    /// a permanent of the filter enters the battlefield or attacks (`EntersBattlefieldOrAttacksAllTriggeredAbility`)
    EntersOrAttacksAll {
        filter: Filter,
        #[serde(default)]
        graveyard: bool,
    },
    /// while this card is in a graveyard, day becomes night or night becomes day
    DayNightChangesInGraveyard,
    /// while this card is in a graveyard, a source you control deals noncombat damage to an opponent
    SourceDealsNoncombatDamageToOpponentInGraveyard,
    /// this permanent phases in (`SourcePhaseInTriggeredAbility`)
    SourcePhaseIn,
    /// this permanent phases out (`SourcePhaseOutTriggeredAbility`)
    SourcePhaseOut,
    /// a permanent of the filter phases in (`PhaseInTriggeredAbility`)
    PhaseInAll {
        filter: Filter,
    },
    /// a card matching `filter` is milled by `who` (`MillTriggeredAbility`), once per card
    CardMilled {
        filter: Filter,
        #[serde(default)]
        who: String,
        #[serde(default)]
        graveyard: bool,
    },
    /// any player wins a coin flip (`WinsCoinFlipTriggeredAbility`)
    WonCoinFlipAny,
    /// you discover (`DISCOVERED`)
    Discovered {
        #[serde(default)]
        who: String,
    },
    /// you pay life (`LIFE_PAID`)
    LifePaid {
        #[serde(default)]
        who: String,
    },
    /// a creature or creature spell you control becomes the target of a spell or ability an opponent controls
    /// (Surrak, Elusive Hunter)
    SurrakTargeted,
    /// an opponent searches their library (Wan Shi Tong)
    OpponentSearchesLibrary,
    /// a Saga's chapter ability: lore counters were added that reached chapter `n`
    Chapter {
        n: u32,
    },
    /// battalion: this and at least two other creatures attack (`BattalionAbility`)
    Battalion,
    /// inspired: this becomes untapped (`InspiredAbility`, the `UNTAPPED` event)
    BecomesUntapped,
    /// eerie: an enchantment you control enters, or you fully unlock a Room (`EerieAbility`)
    Eerie {
        /// it triggers from its owner's graveyard instead of the battlefield (`Zone.GRAVEYARD`: Fear of Infinity)
        #[serde(default)]
        graveyard: bool,
    },
    /// you put one or more counters (of `counter`; any kind when empty) on a permanent of the filter, once each time
    /// (`PutCounterOnPermanentTriggeredAbility`, `COUNTERS_ADDED`): X is how many; with a target pointer, at it
    CountersPut {
        filter: Filter,
        #[serde(default)]
        counter: String,
    },
    /// a `counter` counter (any kind when empty) is put on a permanent of the filter, once for each counter
    /// (`COUNTER_ADDED`, a card's own trigger class: Knight of Wundagore, Hollowmurk Siege); `who` put it ("you",
    /// "opponent", "any"); it points at the permanent
    CounterAddedAll {
        filter: Filter,
        #[serde(default)]
        counter: String,
        #[serde(default)]
        who: String,
    },
    /// one or more `counter` counters (any kind when empty) are put on a permanent of the filter, once each time
    /// (`COUNTERS_ADDED`, a card's own trigger class): `who` put them; X is how many, and it points at the permanent.
    /// With `first_time`, only the first time this turn such counters were put on that permanent
    /// (`CountersAddedFirstTimeWatcher`, `BoostCountersAddedFirstTimeWatcher`: Stalwart Successor, Axgard Artisan)
    CountersAddedAll {
        filter: Filter,
        #[serde(default)]
        counter: String,
        #[serde(default)]
        who: String,
        #[serde(default)]
        first_time: bool,
        #[serde(default)]
        graveyard: bool,
    },
    /// a permanent of the filter becomes renowned (`BECOMES_RENOWNED`, a card's own trigger class: Valeron
    /// Wardens); it points at the permanent
    BecomesRenownedAll {
        filter: Filter,
    },
    /// you give a gift (`GAVE_GIFT`, a card's own trigger class: Jolly Gerbils)
    GaveGift,
    /// a spell or ability you control counters a spell (`SpellCounteredControllerTriggeredAbility`, `COUNTERED`:
    /// Baral, Chief of Compliance)
    SpellCounteredYou,
    /// a token of the filter is created (`CREATED_TOKEN`, a card's own trigger class: Voldaren Bloodcaster) under
    /// the control of `who` ("you", "opponent", "any"); it points at the token
    TokenCreated {
        filter: Filter,
        #[serde(default)]
        who: String,
    },
    /// you activate an ability that isn't a mana ability, of `kind` ("exhaust", "power_up", "boast", "any";
    /// "creature_or_land": of a creature or land permanent) (`ActivateAbilityTriggeredAbility`, `ACTIVATED_ABILITY`);
    /// with `opponent`, an opponent activates it (Runic Armasaur)
    /// "artifact": of an artifact (`ArtifactSourcePredicate`), "attached": of the permanent the trigger's source is
    /// attached to (`AbilitySourceAttachedPredicate`), "targets_creature_or_player": one that targets a creature or a
    /// player (`TargetsPermanentOrPlayerPredicate`); with `pointer` (`SetTargetPointer.SPELL`), the trigger points
    /// at the ability activated (its source, the topmost stack object of it: what `CopyStackObjectEffect` copies)
    AbilityActivated {
        kind: String,
        #[serde(default)]
        opponent: bool,
        #[serde(default)]
        pointer: bool,
        #[serde(default)]
        graveyard: bool,
        #[serde(default)]
        command: bool,
        #[serde(default)]
        any_player: bool,
    },
    /// the final chapter ability of a Saga you control resolves (`FinalChapterAbilityResolvesTriggeredAbility`:
    /// Tom Bombadil, Narci, Fable Singer)
    FinalChapterResolves {
        #[serde(default)]
        remember_saga: bool,
    },
    /// step-begins trigger active in specific zones (`Zone.EXILED`, `Zone.ALL`, etc.: Darigaaz Reincarnated,
    /// Curse of the Cabal, Firemane Angel)
    StepBeginsZone {
        step: String,
        who: String,
        zones: Vec<String>,
    },
    /// you activate a loyalty ability of a planeswalker (of `subtype`, when it's set)
    /// (`ActivatePlaneswalkerLoyaltyAbilityTriggeredAbility`); with `pointer`, the trigger points at that ability
    LoyaltyActivated {
        #[serde(default)]
        subtype: String,
        #[serde(default)]
        pointer: bool,
    },
    /// a creature you control explores (`CreatureExploresTriggeredAbility`, `EXPLORED`)
    Explores,
    /// you proliferate (`ProliferatedControllerTriggeredAbility`, `PROLIFERATED`)
    YouProliferate {
        /// it triggers from its owner's graveyard instead of the battlefield (`Zone.GRAVEYARD`: Voidwing Hybrid)
        #[serde(default)]
        graveyard: bool,
    },
    /// you get one or more {E} (`COUNTERS_ADDED` of energy on you: Fabrication Module's own trigger class)
    YouGetEnergy,
    /// you manifest dread (`MANIFESTED_DREAD`: Paranormal Analyst's own trigger class); the trigger points at the
    /// cards that manifest dread put into the graveyard
    YouManifestDread,
    /// a player loses the game (`PlayerLosesTheGameTriggeredAbility`: Blood Tyrant)
    PlayerLoses,
    /// this attacks for the first time each turn (`AttacksFirstTimeTriggeredAbility`)
    AttacksFirstTime,
    /// you surveil (`SurveilTriggeredAbility`, `SURVEILED`), or scry (`ScryTriggeredAbility`, `SCRIED`): X is the amount
    YouSurveilOrScry {
        surveil: bool,
        /// from its card in its owner's graveyard (`Zone.GRAVEYARD`: Blood Operative)
        #[serde(default)]
        graveyard: bool,
    },
    /// a Career timed twist (`CareerTimedTwists.AtTurn`, `crate::career`): at the beginning of any upkeep of turn
    /// `turn` or later; once each game
    CareerTurn {
        turn: u32,
    },
    /// `EchoAbility`: at the beginning of your upkeep, if echo hasn't been paid under your control since ETB
    EchoUpkeep,
    /// `ShahOfNaarIsleTriggeredAbility`: when `{this}`'s echo cost is paid
    EchoPaid,
    /// `ReyhanLastOfTheAbzanTriggeredAbility`: whenever a creature you control dies or is put into the command zone with +1/+1 counters (X = count)
    CreatureWithP1P1CountersDiesOrCommandZone,
    /// `CloakOfConfusionTriggeredAbility`: whenever enchanted creature attacks and isn't blocked (target pointer = defending player)
    EnchantedAttacksUnblocked,
    /// `ManaWebTriggeredAbility`: whenever a land an opponent controls is tapped for mana (`entering` = tapped land)
    OpponentTapsLandForMana,
    /// `RiverSongTriggeredAbility`: whenever an opponent scries, surveils, or searches their library
    OpponentScriesSurveilsOrSearches,
    /// `CurseOfShakenFaithTriggeredAbility`: whenever enchanted player casts a 2nd+ spell this turn or copies a spell
    CurseOfShakenFaith,
    /// `AshnodTheUncaringTriggeredAbility`: whenever you activate a nonmana ability of an artifact or creature and sacrificed a permanent to activate it
    AshnodActivatedSacrifice,
    /// `KeranosGodOfStormsTriggeredAbility`: first card drawn on your turn is a land
    KeranosDrawLand,
    /// `KeranosGodOfStormsTriggeredAbility`: first card drawn on your turn is a nonland
    KeranosDrawNonland,
    /// `BoldPlagiaristTriggeredAbility`: whenever an opponent puts counters on a creature they control
    OpponentPutsCountersOnOwnCreature,
    /// `ParnesseTheSubtleBrushCopySpellTriggeredAbility`: whenever you copy a spell
    YouCopySpell,
    /// `MistbindCliqueAbility`: when a permanent is championed with `{this}`
    ChampionedSource,
    /// `SatoruUmezawaTriggeredAbility`: whenever you activate a ninjutsu ability
    YouActivateNinjutsu,
    /// `KalamaxTheStormsireSpellCastAbility`: whenever you cast your first instant spell each turn while `{this}` is tapped
    KalamaxFirstInstant,
    /// `KalamaxTheStormsireCopyTriggeredAbility`: whenever you copy an instant spell
    YouCopyInstantSpell,
    /// `ImodaneThePyrohammerTriggeredAbility`: whenever an instant/sorcery you control targeting only a single creature deals damage to it
    ImodaneSingleCreatureSpellDamage,
    /// `PopularEntertainerAbility`: whenever one or more creatures you control deal combat damage to a player
    PopularEntertainer,
    /// `DeathKissAdjusterTriggeredAbility`: whenever a creature an opponent controls attacks one of your opponents
    OpponentCreatureAttacksOpponent,
    /// `CombatCalligrapherTriggeredAbility`: whenever a player attacks one of your opponents
    PlayerAttacksYourOpponent,
    /// `WeddingRingTriggeredAbility(true)`: whenever an opponent who controls a Wedding Ring draws a card on their turn
    OpponentWithWeddingRingDraws,
    /// `WeddingRingTriggeredAbility(false)`: whenever an opponent who controls a Wedding Ring gains life on their turn
    OpponentWithWeddingRingGainsLife,
    /// `HeroOfBretagardTriggeredAbility`: whenever cards are exiled from your hand or permanents are exiled by your spell/ability
    HeroOfBretagardExiled,
    /// `SentinelTowerTriggeredAbility`: whenever an instant or sorcery spell is cast during your turn
    InstantOrSorceryCastYourTurn,
    /// `TalonOfPainTriggeredAbility`: whenever another source you control deals damage to an opponent
    OtherControlledSourceDamagesOpponent,
    /// `CurseOfVengeanceTriggeredAbility`: whenever enchanted player casts a spell
    EnchantedPlayerCastsSpell,
    /// `CurseOfVengeancePlayerLosesTriggeredAbility`: when enchanted player loses the game
    EnchantedPlayerLosesGame,
    /// `FlamescrollCelebrantTriggeredAbility`: whenever an opponent activates an ability that isn't a mana ability
    OpponentActivatesNonManaAbility,
    /// `CarpetOfFlowersTriggeredAbility`: at the beginning of each of your main phases, if not used this turn
    YourMainPhaseCarpet,
    /// `RanarTheEverWatchfulTriggeredAbility`: whenever you exile cards from hand or permanents from battlefield
    RanarExiled,
    /// `AbolethSpawnTriggeredAbility`: whenever an opponent's creature enters and triggers one of its own abilities
    OpponentCreatureEntersTriggers,
    /// `TaleOfKataraAndTophTriggeredAbility`: whenever this creature becomes tapped for the first time on your turn
    FirstTapOnYourTurn,
    /// `AragornCompanyLeaderTriggeredAbility`: whenever you put one or more counters on `{this}`
    CountersPutOnSource,
    /// `FirebenderAscensionTriggeredAbility`: whenever a creature you control attacking triggers one of its abilities
    ControlledCreatureAttackTriggers,
    /// `KharnTheBetrayerTriggeredAbility`: when you lose control of `{this}`
    LoseControlOfSource,
    /// `GandalfOfTheSecretFireTriggeredAbility`: whenever you cast an instant/sorcery from hand on opponent's turn
    CastInstantOrSorceryFromHandOpponentTurn,
    /// `StruggleForProjectRadCountersTriggeredAbility`: whenever a player attacks you with one or more creatures
    PlayerAttacksYouWithOneOrMore,
    /// `SaviorOfOllenbockTriggeredAbility`: whenever `{this}` trains
    SourceTrains,
    /// `BreechesBrazenPlundererTriggeredAbility`: whenever one or more Pirates you control deal damage to an opponent
    PiratesDealDamageToOpponents,
    /// `RikuOfManyPathsTriggeredAbility`: whenever you cast a modal spell (`item.x = modes_chosen`)
    CastModalSpell,
    /// `FacedDilemmaTriggeredAbility`: whenever you face a dilemma (CR 700.17: choose one or more modes)
    FacedDilemma {
        #[serde(default)]
        graveyard: bool,
    },
    /// `ZinniaOffspringTriggeredAbility`: whenever a creature enters under your control whose offspring cost was paid
    OffspringCreatureEnters,
    /// `CaptainMarvelApexAvengerTriggeredAbility`: whenever you put one or more counters on another non-Kree creature
    PutCountersOnAnotherNonKreeCreature,
    /// `VoltaicVisionaryTriggeredAbility`: whenever you play a card exiled with `{this}`
    PlayCardExiledWithSource,
    /// `TravelingPlagueTriggeredAbility`: when enchanted creature leaves battlefield, return `{this}` from graveyard
    EnchantedLeavesReturnFromGraveyard,
    /// `MightyServantOfLeukOTriggeredAbility`: first time `{this}` is crewed this turn by exact `count` creatures
    FirstCrewedByExactCount {
        count: usize,
    },
    /// `AlaniaDivergentStorm`: first instant, first sorcery, or first other Otter spell you cast this turn
    CastFirstInstantSorceryOrOtter,
    /// `CemeteryGatekeeperTriggeredAbility`: whenever a player plays a land or casts a spell sharing a card type with exiled card
    PlayLandOrCastSpellSharesExiledType,
    /// `DereviEmpyrialTacticianTriggeredAbility`: enters or controlled creature deals combat damage to a player
    EntersOrControlledCreatureCombatDamageToPlayer,
    /// `GrenzoHavocRaiserTriggeredAbility`: controlled creature deals combat damage to a player
    ControlledCreatureCombatDamageToPlayer,
    /// `ZurgoAndOjutaiTriggeredAbility`: one or more Dragons you control deal combat damage to a player or battle
    DragonsCombatDamageToPlayerOrBattle,
    /// `GarlandRoyalKidnapperTriggeredAbility`: whenever an opponent becomes the monarch
    OpponentBecomesMonarch,
    /// `TheTemporalAnchorTriggeredAbility`: whenever you put 1+ cards on bottom while scrying (`t.x = count`)
    ScryBottom,
    /// `ParapetThrasherTriggeredAbility`: one or more Dragons you control deal combat damage to an opponent
    DragonsCombatDamageToOpponent,
    /// `ArniMetalbrowTriggeredAbility`: controlled creature attacks or enters attacking (`t.x = mana_value`)
    ControlledCreatureAttacksOrEntersAttacking,
    /// `GaleaKindlerOfHopeTriggeredAbility`: whenever you cast an Equipment spell from your library
    CastEquipmentFromLibrary,
    /// `NightDealingsTriggeredAbility`: whenever a source you control deals damage to another player (`t.x = amount`)
    ControlledSourceDealsDamageToOtherPlayer,
    /// `MangarasEquityTriggeredAbility`: whenever a creature of chosen color damages you or a white creature you control
    ChosenColorCreatureDamagesYouOrWhiteCreature,
    /// `ZurzothChaosRiderDrawAbility`: whenever an opponent draws their first card on a turn that isn't theirs
    OpponentFirstDrawNotTheirTurn,
    /// `ZurzothChaosRiderAttackAbility`: whenever one or more Devils you control attack one or more players
    DevilsAttackPlayers,
    /// `ErayoSoratamiAscendantTriggeredAbility`: whenever the fourth spell of a turn is cast
    FourthSpellOfTurn,
    /// `ErayosEssenceTriggeredAbility`: whenever an opponent casts their first spell each turn
    OpponentFirstSpellEachTurn,
    /// `SowerOfDiscordTriggeredAbility`: whenever damage is dealt to one of the chosen players
    SowerChosenPlayerDamaged,
    /// `FishingPoleTriggeredAbility`: whenever equipped creature becomes untapped
    EquippedBecomesUntapped,
    /// `VizierOfTheAnointedTriggeredAbility`: whenever you activate an embalm or eternalize ability
    ActivateEmbalmOrEternalize,
    /// `TombstoneStairwellTriggeredAbility`: at beginning of each end step or when `{this}` leaves battlefield
    EndStepOrSourceLeaves,
    /// `FarrelsMantleTriggeredAbility`: whenever enchanted creature attacks and isn't blocked
    EnchantedAttacksNotBlocked,
    /// `TheTwelfthDoctorCopyTriggeredAbility`: whenever you copy a spell
    SpellCopied,
    /// `TahngarthFirstMateTriggeredAbility`: whenever an opponent attacks with 1+ creatures while `{this}` is tapped
    OpponentAttacksWhileSourceTapped,
    /// `TheFourthDoctorTriggeredAbility`: when you play a historic card from top of library via The Fourth Doctor
    FourthDoctorPlayed,
    /// `CAMPTriggeredAbility`: whenever fortified land is tapped for mana
    FortifiedLandTappedForMana,
    /// `NecroticPlague`: when enchanted creature dies (reassigned to dead creature's controller)
    DiesAttachedNecroticPlague,
    /// `ArceeAcrobaticCoupeTriggeredAbility`: whenever you cast a spell targeting 1+ creatures or Vehicles you control
    CastSpellTargetingOwnCreatureOrVehicle,
    /// `EmetSelchOfTheThirdSeatAbility`: whenever one or more opponents lose life
    OpponentsLoseLifeBatch,
    /// `CaptainAmericaLivingLegendTriggeredAbility`: whenever a creature you control becomes tapped for first time during your turn
    ControlledCreatureBecomesTappedFirstTimeYourTurn,
    /// `UltimaOriginOfOblivionTriggeredManaAbility`: whenever you tap a land for `{C}`
    TapLandForColorless,
    /// `KarplusanMinotaurFlipLoseTriggeredAbility`: whenever you lose a coin flip
    LoseCoinFlip,
    /// `AgrusKosEternalSoldierTriggeredAbility`: whenever `{this}` becomes the target of an ability targeting only it
    TargetedByAbilityOnlySource,
    /// `ArchnemesisAttackTriggeredAbility`: whenever you attack enchanted player
    YouAttackEnchantedPlayer,
    /// `PsychicBattleTriggeredAbility`: whenever a player chooses one or more targets
    PsychicBattle,
    /// `GripOfChaosTriggeredAbility`: whenever a spell or ability is put onto the stack with a single target
    GripOfChaos,
    /// `CityInABottleStateTriggeredAbility`: nontoken Arabian Nights permanent other than source on battlefield
    CityInABottleState,
    /// `ShinryuTranscendentRivalTriggeredAbility`: when the chosen player loses the game
    ChosenPlayerLoses,
    /// `RiskyMoveTriggeredAbility`: when you gain control of source from another player
    GainedControlSource,
    /// `GusthasScepterTriggeredAbility`: when you lose control of source
    LostControlSource,
    /// `BlasterCombatDJTriggeredAbility`: whenever you put 1+ `+1/+1` counters on source
    BlasterCounterAdded,
    /// `GodsendTriggeredAbility`: whenever equipped creature blocks or becomes blocked by 1+ creatures
    GodsendBlocksOrBlocked,
    /// `ExterminatorMagmarchTriggeredAbility`: whenever you cast an instant/sorcery targeting single opponent nonland perm
    ExterminatorMagmarchCast,
    /// `AvatarAangTriggeredAbility`: whenever you waterbend, earthbend, firebend, or airbend
    AvatarAangBend,
    /// `ProwlStoicStrategistTriggeredAbility`: whenever a player plays a card exiled with source
    ProwlExiledPlayed,
    /// `GrellPhilosopherTriggeredAbility`: when `{this}` enters or at the beginning of your upkeep
    EntersOrYourUpkeep,
    /// `KayaSpiritsJusticeTriggeredAbility`: whenever 1+ creatures you control and/or creature cards in your gy are exiled
    YourCreaturesExiled,
    /// `AsBecomesAttachedToCreatureSourceAbility`: as source becomes attached to a creature
    BecomesAttachedToCreature,
    /// `ShareTheSpoilsExileETBAndPlayerLossAbility`: when source enters or an opponent loses the game
    EntersOrOpponentLoses,
    /// `ShareTheSpoilsExileCardWhenPlayACardAbility`: whenever a player plays a card exiled with source
    ShareTheSpoilsCardPlayed,
    /// `TawnossCoffinTriggeredAbility`: when source leaves the battlefield or becomes untapped
    LeavesOrUntapsSource,
    /// `ToralfGodOfFuryTriggeredAbility`: whenever an opponent's creature/planeswalker takes excess noncombat damage
    OpponentExcessNoncombatDamage,
    /// a Career timed twist (`CareerTimedTwists.AtLife`): a state trigger, `seat`'s life is `life` or less; once each
    /// game, and held back while another of its source's waits or is on the stack (`StateTriggeredAbility`)
    CareerLife {
        seat: usize,
        life: i32,
    },
    /// a Career timed twist (`CareerTimedTwists.OnCast`): `seat` casts a spell named `card` (any case); once each game
    CareerCast {
        seat: usize,
        card: String,
    },
    /// enchanted player is dealt damage (`GrievousWoundTriggeredAbility`, `DAMAGED_BATCH_FOR_ONE_PLAYER`)
    EnchantedPlayerDealtDamage,
    /// a permanent matching `filter` you control meditates (`JediTrainingTriggeredAbility`, `MEDITATED`)
    CreatureMeditates {
        filter: Filter,
    },
    /// an opponent commits a crime (`PatrollingPeacemakerTriggeredAbility`)
    OpponentCommitsCrime,
    /// a creature you control mutates (`EssenceSymbioteTriggeredAbility`, `CREATURE_MUTATED`)
    CreatureMutates,
    /// an opponent loses life from a source other than combat damage (`SithRavagerTriggeredAbility`)
    OpponentLosesNoncombatLife,
    /// `NoQuarterTriggeredAbility`: blocker declared with lesser (`destroy_blocker = true`) or greater power
    BlockerDeclaredPowerCmp {
        destroy_blocker: bool,
    },
    /// you investigate (`ValMaroonedSurveyorTriggeredAbility`, `INVESTIGATED`)
    Investigated,
    /// another source you control deals exactly `amount` damage to a permanent or player (`GhyrsonStarnKelermorphTriggeredAbility`)
    AnotherSourceDealsExactDamage {
        amount: i32,
    },
    /// an instant or sorcery spell you control deals damage to an opponent (`SatyrFiredancerTriggeredAbility`)
    InstantOrSorceryDamagesOpponent,
    /// `QuakebringerTriggeredAbility`: upkeep trigger on battlefield, or in your graveyard while you control `filter`
    UpkeepBattlefieldOrGyWithFilter {
        filter: Filter,
    },
    /// `ErebossTitanTriggeredAbility`: while in your graveyard, a card matching `filter` leaves an opponent's graveyard
    CardLeavesOpponentGraveyard {
        filter: Filter,
    },
    /// `AllWillBeOneTriggeredAbility`: you put one or more counters on a permanent or player
    YouPutCountersOnPermOrPlayer,
    /// `SelflessSquireTriggeredAbility`: damage that would be dealt to you is prevented
    DamageToYouPrevented,
    /// `HistoriansBoonTriggeredAbility`: final chapter ability of a Saga you control triggers
    FinalChapterTriggers,
    /// `StrictProctorTriggeredAbility`: a permanent entering the battlefield causes a triggered ability to trigger
    EtbAbilityTriggered,
    /// `SacredGroundTriggeredAbility`: an opponent's spell or ability causes a land you own to die
    OpponentCausesYourLandToDie,
    /// `KarmicJusticeTriggeredAbility`: an opponent's spell or ability destroys a noncreature permanent you control
    OpponentDestroysYourNoncreature,
    /// `FoulEmissaryTriggeredAbility`: sacrificed while casting a spell with emerge
    SacrificedForEmerge,
    /// `MarketGnomeTriggeredAbility`: exiled from the battlefield while activating a craft ability
    ExiledWhileCrafting,
    /// `StudentOfElementsHasFlyingAbility`: state trigger firing while source has `ability`
    SourceHasAbility {
        ability: Box<AbilityDef>,
    },
    /// `WoodenStake` / `Venom`: attached creature blocks or becomes blocked by a creature matching `filter`
    BlocksOrBlockedAttachedFilter {
        filter: Filter,
    },
    /// `GuardianOfNewBenaliaTriggeredAbility`: whenever source enlists a creature
    SourceEnlists,
    /// `StaffOfTheStorytellerTriggeredAbility`: whenever you create one or more tokens matching `filter`
    CreatedTokensBatch {
        filter: Filter,
    },
    /// `VengefulPharaohTriggeredAbility`: combat damage dealt to you or your planeswalker while source is in graveyard
    YouOrYourPwCombatDamagedInGy,
    /// `FallOfCairAndrosTriggeredAbility`: opponent's creature dealt excess noncombat damage (X = total excess)
    OpponentCreatureExcessNoncombatDamage,
    /// `FiresongAndSunspeakerTriggeredAbility`: a spell matching `filter` causes you to gain life
    SpellCausesLifeGain {
        filter: Filter,
    },
    /// `CovetedJewelTriggeredAbility`: one or more opponent creatures attack you and aren't blocked
    OpponentAttacksYouUnblocked,
    /// `BloodletterStateTriggeredAbility`: three or more nonland permanents share the same starting letter
    ThreeNonlandSameInitial,
    /// `EllieBrickMasterTriggeredAbility`: a player attacks one of your opponents
    DefenderAttackedOpponent,
    /// `ErdwalIlluminatorTriggeredAbility`: whenever you investigate for the first time each turn
    FirstInvestigateThisTurn,
    /// `MalcolmKeenEyedNavigatorTriggeredAbility`: one or more Pirates you control deal damage to opponents (X = distinct opponents)
    PiratesDamageOpponentsBatch,
    /// `TyvarTheBellicoseTriggeredAbility`: a mana ability of source resolves (X = amount of mana produced)
    SourceManaAbilityResolves,
    /// `AegisOfTheLegionTriggeredAbility`: equipped creature mentors a creature
    AttachedMentors,
    /// `VaziKeenNegotiatorOpponentCastsOrActivatesTriggeredAbility`: opponent casts a spell or activates an ability using Treasure mana
    OpponentCastsOrActivatesTreasurePaid,
    /// `KarazikarTheEyeTyrantSecondTriggeredAbility`: an opponent attacks another one of your opponents
    OpponentAttacksOpponent,
    /// `ScrapTrawlerTriggeredAbility`: this or another artifact you control dies, setting `x` to its mana value
    ArtifactDiesToGyWithMv,
    /// `StubbornBurrowfiendTriggeredAbility`: this permanent becomes saddled
    BecomesSaddledSource,
    /// `NeerdivDeviousDiverTriggeredAbility`: you cast a spell from your graveyard or activate an ability of a card in your graveyard
    CastOrActivateFromGraveyard,
    /// `RoccoStreetChefTriggeredAbility`: a player plays a land from exile or casts a spell from exile
    PlayOrCastFromExile,
    /// `SpiritualFocusTriggeredAbility`: a spell or ability an opponent controls causes you to discard a card
    DiscardedByOpponentSpellOrAbility,
    /// `WidespreadPanicTriggeredAbility`: a spell or ability causes its controller to shuffle their library
    LibraryShuffledByController,
    /// `TheGirlInTheFireplaceTriggeredAbility`: a creature you control deals combat damage to a player
    ControlledCreatureDealsCombatDamageToPlayer,
    /// `DelifsCubeTriggeredAbility` / `DelifsConeTriggeredAbility`: the delayed trigger's target creature attacks and isn't blocked
    DelayedTargetUnblocked,
    /// `AgentMariaHillTriggeredAbility`: this creature becomes tapped to pay a teamwork cost
    TappedForTeamwork,
    /// `GideonTheOathlessLoyaltyAbility`: an opponent activates a loyalty ability
    OpponentLoyaltyActivated,
    /// `SengirTheDarkBaronTriggeredAbility`: another player loses the game (X = their start-of-turn life)
    AnotherPlayerLoses,
    /// `RamsesAssassinLordTriggeredAbility`: a player attacked this turn by your Assassin loses the game
    OpponentAttackedByAssassinLoses,
    /// `BloodfeatherPhoenixTriggeredAbility`: from graveyard, an instant or sorcery spell you control deals damage to an opponent or battle
    InstantOrSorceryDamagesOpponentOrBattle,
    /// `ChandraFireArtisanTriggeredAbility` / `RegenerationsRestoredTriggeredAbility`: one or more counters of `counter` removed from source (X = removed)
    CountersRemovedSource {
        counter: String,
    },
    /// `JusticeTriggeredAbility`: a red creature or spell deals damage (X = amount, player pointer = controller)
    RedCreatureOrSpellDealsDamage,
    /// `ParadoxHazeTriggeredAbility`: beginning of enchanted player's first upkeep each turn
    EnchantedFirstUpkeep,
    /// `FoeRazerRegentTriggeredAbility`: a creature you control fights (target pointer = that creature)
    ControlledCreatureFights,
    /// `RendmawCreakingNestTriggeredAbility`: this enters or you play a card with two or more card types
    RendmawEntersOrPlayMultiType,
    /// `BreenaTheDemagogueTriggeredAbility`: a player attacks an opponent with more life than another opponent
    AttackOpponentMoreLife,
    /// `TheMillenniumCalendarTriggeredAbility`: you untap one or more permanents during your untap step (X = count)
    UntappedDuringUntapStepBatch,
    /// `BalduvianFallenAbility` / `HibernationsEndAbility`: source's cumulative upkeep was paid (X = B+R spent)
    PaidCumulativeUpkeepSource,
    /// `ThoughtLashTriggeredAbility`: player didn't pay source's cumulative upkeep
    DidntPayCumulativeUpkeepSource,
    /// `UrzasMiter`: an artifact you control is put into a graveyard from the battlefield without being sacrificed
    ArtifactDiesNotSacrificed,
    /// `BoobyTrapTriggeredAbility`: chosen player draws the card named for source (revealing each draw)
    ChosenPlayerDrawsNamedCard,
    /// `NightmaresAndDaydreamsTriggeredAbility`: `who` casts a spell matching `filter` (X = spell mana value)
    SpellCastWithMv {
        filter: Filter,
        #[serde(default)]
        who: String,
    },
    /// `CaseFileAuditorTriggeredAbility`: you solve a Case
    CaseSolved,
    /// `RuneTailKitsuneAscendantFlipAbility`: state trigger when your life is at least `n`
    YourLifeAtLeast {
        n: i32,
    },
    /// `MirkwoodTrapperTriggerAttackYou`: a player attacks you (`DEFENDER_ATTACKED` where defender == you)
    PlayerAttacksYou,
    /// `MirrorShieldHopliteTriggeredAbility`: a creature you control becomes the target of a backup ability
    CreatureTargetedByBackup,
}

/// Mana abilities as `ManaUtil.tryToAutoPay` tells them apart: a basic one (`{T}: Add {G}`, pain lands too), one of
/// any color, or another kind (which turns auto-pay off for that permanent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManaKind {
    Basic,
    AnyColor,
    Other,
}

/// Conditions (Java's `Condition`s), checked for the controller of a source.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "c", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// a card's own `Condition` class, written in Rust (`src/cards/`)
    Card {
        handler: crate::rules::cards::ConditionHandler,
    },
    /// `MeldCondition`: you both own and control the source and a permanent of `card_type` named `with` (attacking
    /// too, when `attacking`)
    Meld {
        with: String,
        card_type: CardType,
        #[serde(default)]
        attacking: bool,
    },
    /// `SourceHasCountersCondition`: the source has a counter of any kind
    SourceHasCounters,
    /// `EnchantedSourceCondition` (an enchantment attached), or also an Equipment (Novice Knight's)
    SourceAttached {
        #[serde(default)]
        equipment: bool,
    },
    /// `SourceAttackingAloneCondition`: it's the only creature attacking
    SourceAttackingAlone,
    /// `SaddledCondition`: the source became saddled this turn (`SaddledMountWatcher`)
    SourceSaddled,
    /// `ImpendingCondition`: the source was cast for its impending cost
    Impending,
    /// pack tactics: the attacking creatures' total power is `n` or more
    AttackingPower {
        n: i32,
    },
    /// delirium: four or more card types among cards in your graveyard
    Delirium,
    /// `PlayLandCondition`: you played a land this turn
    PlayedLand,
    /// `BloodthirstWatcher`: an opponent was dealt damage this turn
    OpponentDealtDamage,
    /// `CardsInExileCondition`: at least `n` cards in exile
    CardsInExile {
        n: usize,
    },
    /// `KickedCondition`: the spell was kicked (only a spell or what it put on the battlefield knows)
    Kicked,
    /// `KickedCondition.TWICE`: the spell was kicked at least twice
    KickedTwice,
    /// `KickedCostCondition`: the spell was kicked with the specific kicker cost string (e.g. "{R}")
    KickedCost {
        cost: String,
    },
    /// `OffspringCondition`: the permanent's offspring cost was paid
    Offspring,
    /// `EvokedCondition`: cast for its evoke cost
    Evoked,
    /// `ProwlCostWasPaidCondition`: cast for its prowl cost
    ProwlCostWasPaid,
    /// `SourceOnBattlefieldCondition`: the source permanent is still on the battlefield
    SourceOnBattlefield,
    /// the source is in one of the listed zones (`FiremaneAngelCondition`: battlefield or graveyard)
    SourceInZones {
        zones: Vec<String>,
    },
    /// `SourceOnBattlefieldOrCommandZoneCondition`: source is on the battlefield or in the command zone
    SourceOnBattlefieldOrCommandZone,
    /// `DevouredCreaturesCondition`: source devoured `cmp n` creatures
    DevouredCreatures {
        cmp: Cmp,
        n: i32,
    },
    /// `MadnessAbility.getCondition()`: this spell was cast for its madness cost
    Madness,
    /// `TwoOfManaColorSpentCondition`: at least `n` mana of the color was spent to cast it
    ManaColorSpent {
        color: Color,
        n: u32,
    },
    /// `RaidCondition`: you attacked this turn
    Raid,
    /// `NoSpellsWereCastLastTurnCondition`
    NoSpellsLastTurn,
    /// `TwoOrMoreSpellsWereCastLastTurnCondition`
    TwoSpellsLastTurn,
    /// `EzioAuditoreDaFirenzeCondition`: target player has `n` or less life
    TargetPlayerLifeAtMost {
        n: i32,
    },
    /// `.setTriggersLimitEachGame(n)` (Acrobatic Cheerleader, Emerald Collector, Ruby Collector)
    TriggersLimitEachGame {
        n: u32,
    },
    /// `TallymanOfNurgleCondition`: at least `n` creatures died this turn
    CreaturesDiedThisTurnAtLeast {
        n: u32,
    },
    /// `HotPursuitCondition`: at least `n` players have lost the game
    PlayersLostGameAtLeast {
        n: u32,
    },
    /// `BriarbridgePatrolCondition`: you sacrificed at least `n` permanents of `subtype` this turn
    SacrificedSubtypeThisTurnAtLeast {
        subtype: String,
        n: u32,
    },
    /// a permanent you controlled left the battlefield this turn
    Revolt,
    /// `CitysBlessingCondition`: you have the city's blessing
    CitysBlessing,
    /// max speed: your speed is 4 (`MaxSpeedAbility`, `ControllerSpeedCount` 4 or more)
    MaxSpeed,
    /// `EnduringStoryCondition`: you have an enduring story (storied)
    EnduringStory,
    /// `GiftWasPromisedCondition.TRUE` in a spell's `ConditionalOneShotEffect`: its gift was promised
    GiftPromised,
    /// you cast `n` or more instant and sorcery spells this turn
    InstantsSorceriesCast {
        n: u32,
    },
    /// the source, a spell being cast, targets something of the filter (`SourceTargetsPermanentCondition`)
    SourceTargets {
        filter: Filter,
        /// only its first target (`TargetHasCardTypeCondition`, `TargetHasSuperTypeCondition`,
        /// `TargetHasCounterCondition`: `source.getFirstTarget()`)
        #[serde(default)]
        first: bool,
    },
    /// `MyTurnCondition`
    MyTurn,
    /// `IsMainPhaseCondition.YOURS`: your turn, in a main phase
    MyMainPhase,
    /// `ActivateAsSorceryManaAbility`: your turn, main phase, empty stack, and not while paying a mana cost
    SorcerySpeed,
    /// `ActivatedManaAbilityImpl` with `!player.isInPayManaMode()`: usable only at priority as an instant, not while
    /// paying a mana cost (`Diamond Lion`, `Lion's Eye Diamond`)
    InstantSpeed,
    /// `SourceInGraveyardCondition`: the source is a card in a graveyard
    SourceInGraveyard,
    /// `FirstCombatPhaseCondition`: this turn's own combat phase isn't over (extra ones before it don't count)
    FirstCombatPhase,
    /// `AfterBlockersAreDeclaredCondition`: not in begin combat or declare attackers
    AfterBlockersAreDeclared,
    /// `AfterCombatCondition`: after the end of combat step (postcombat main, end, cleanup)
    AfterCombat,
    /// `CastFromEverywhereSourceCondition`: this permanent was cast
    CastFromEverywhere,
    /// `LifeCompareCondition`: your life (or an opponent's) compared with `n` (or `starting_life + n` when `from_starting`)
    LifeCompare {
        who: String,
        cmp: Cmp,
        n: i32,
        #[serde(default)]
        from_starting: bool,
    },
    /// `PermanentsOnTheBattlefieldCondition` / `YouControlPermanentCondition`: the number of permanents of the filter
    /// (you control, unless `all`) compared with `n`
    Permanents {
        filter: Filter,
        cmp: Cmp,
        n: i32,
        #[serde(default)]
        all: bool,
    },
    /// `SourceHasCounterCondition`: the source has at least `n` counters of the kind
    SourceCounter {
        name: String,
        n: i32,
    },
    Not {
        x: Box<Condition>,
    },
    /// `CompoundCondition`: all of them
    And {
        xs: Vec<Condition>,
    },
    Or {
        xs: Vec<Condition>,
    },
    /// `SolvedSourceCondition.SOLVED`: the source is a solved Case
    Solved,
    /// a creature died this turn
    Morbid,
    /// you've completed a dungeon this game (`CompletedDungeonCondition`, `CompletedDungeonWatcher`)
    CompletedDungeon,
    /// you had a land enter the battlefield under your control this turn (`LandfallCondition`, `LandfallWatcher`)
    Landfall,
    /// you cast a non-Lemur creature spell with flying this turn (Momo's watcher)
    FlierCast,
    /// you gained life this turn
    YouGainedLife,
    /// `YouGainedLifeCondition`: the life you gained this turn compared with `n`
    LifeGained {
        cmp: Cmp,
        n: i32,
    },
    /// you drew `n` or more cards this turn
    DrewCards {
        n: u32,
    },
    /// four or more card types among cards exiled with the source (Keen-Eyed Curator)
    ExiledCardTypes {
        n: usize,
    },
    /// `CastFromHandSourcePermanentCondition`: this permanent was cast from hand
    CastFromHand,
    /// `MyTurnBeforeAttackersDeclaredCondition`: your turn during beginning, precombat main, or beginning of combat
    MyTurnBeforeAttackersDeclared,
    /// `BeforeAttackersAreDeclaredCondition`: during beginning, precombat main, or beginning of combat on any turn
    BeforeAttackersDeclared,
    /// `ChaosLordTriggeredAbility`: you control the same number of permanents as an opponent
    EqualPermanentsAsOpponent,
    /// `ActivatedExhaustCondition`: you haven't activated an exhaust ability this turn
    NotActivatedExhaustThisTurn,
    /// `YavimayaBloomsageCondition`: first target permanent has power `n` or greater
    TargetCreaturePowerAtLeast {
        n: i32,
    },
    /// `AvatarAangCondition`: you waterbended, earthbended, firebended, and airbended this turn
    AvatarAangAllFourBends,
    /// `WeatheredSentinelsCanAttackSomeoneCondition`: some opponent attacked you on their last turn
    WeatheredSentinelsCanAttackSomeone,
    /// `KrovikanVampireCondition`: a creature dealt damage by source this turn died
    KrovikanVampireDealtDamageDied,
    /// `DemonOfFatesDesignCondition`: haven't used Demon of Fate's Design alt cost this turn
    DemonOfFatesDesignUnused,
    /// `TazriStalwartSurvivorCondition`: source has another activated ability
    SourceHasOtherActivatedAbility,
    /// `KytheonHeroOfAkrosCondition`: source and at least two other creatures attacked this combat
    SourceAndTwoOtherAttackedThisCombat,
    /// `AllLandsAreSubtypeCondition`: all lands on the battlefield have `subtype`
    AllLandsAreSubtype {
        subtype: String,
    },
    /// `IsStepCondition`: current step matches `step` (and active player is you when `only_yours`)
    IsStep {
        step: String,
        #[serde(default = "yes")]
        only_yours: bool,
    },
    /// `IsPhaseCondition`: current phase matches `phase` (and active player is you when `only_yours`)
    IsPhase {
        phase: String,
        #[serde(default)]
        only_yours: bool,
    },
    SourceEnteredThisTurn,
    /// `SourceAttackingCondition`
    SourceAttacking,
    /// renown's intervening "if": the source is renowned (`Permanent.isRenowned`)
    SourceRenowned,
    /// `MonstrousCondition`: the source is monstrous
    Monstrous,
    /// `TributeNotPaidCondition`: the opponent asked didn't pay the source's tribute
    TributeNotPaid,
    /// `ModeChoice.checkMode`: the source's mode chosen as it entered (`ChooseModeEffect`) is this one (a Siege's
    /// "Khans" or "Dragons")
    ModeChosen {
        mode: String,
    },
    /// `SourcePreparedCondition`: the source is on the battlefield, prepared (or not, `prepared: false`)
    SourcePrepared {
        prepared: bool,
    },
    /// survival's intervening "if": the source is tapped
    SourceTapped,
    /// boast: the source attacked this turn (`BoastCondition`)
    SourceAttackedThisTurn,
    /// `AttackedOrBlockedThisCombatSourceCondition` (checked at end of combat, before it's removed from combat)
    AttackedOrBlockedThisCombat,
    /// `CardsInControllerGraveyardCondition`, spell mastery: at least `n` cards of the filter in your graveyard
    CardsInGraveyard {
        filter: Filter,
        n: i32,
    },
    /// you sacrificed at least `n` permanents this turn
    SacrificedThisTurn {
        n: i32,
    },
    /// `OpusCondition`: five or more mana was spent to cast the spell that set off the trigger
    Opus,
    /// mana from a Treasure was spent to cast the source (`TreasureSpentToCastCondition`)
    TreasureSpent,
    /// the source Class is at least level `n`
    ClassLevel {
        n: u32,
    },
    /// `OpponentsLostLifeCondition`: an opponent lost life this turn
    OpponentsLostLife,
    /// `HateCondition`: an opponent lost life from a source other than combat damage this turn
    Hate,
    /// `SourceIsEnchantmentCondition`: the source permanent is an enchantment
    SourceIsEnchantment,
    /// `AttackedThisStepCondition`: a creature is attacking you this step
    AttackedThisStep,
    /// `OpponentDealtNoncombatDamageCondition.LAST_TURN`: an opponent was dealt noncombat damage last turn
    OpponentDealtNoncombatDamageLastTurn,
    /// `YouAreMonarch` / `MonarchIsSourceControllerCondition`
    YouAreMonarch,
    /// `KnightsOfTheBlackRoseWatcher`: you were the monarch as the current turn began
    WasMonarchAtTurnStart,
    /// `MonarchIsNotSetCondition`: nobody is the monarch yet
    MonarchIsNotSet,
    /// `CardsInAnyLibraryCondition`: any player's library size compares to `n`
    CardsInAnyLibrary {
        cmp: Cmp,
        n: i32,
    },
    /// `MostCommonColorCondition`: `color` is (tied for, unless `mono`) the most common color among active permanents
    MostCommonColor {
        color: Color,
        #[serde(default)]
        mono: bool,
    },
    /// `HaveInitiativeCondition`: you have the initiative
    HaveInitiative,
    /// `RavenousAbilityCondition`: X cast value >= n
    CastXAtLeast {
        n: i32,
    },
    /// `MoreCardsInHandThanOpponentsCondition`: you have more cards in hand than each opponent
    MoreCardsInHandThanOpponents,
    /// `BeforeBlockersAreDeclaredCondition`: current step is before declare blockers
    BeforeBlockersAreDeclared,
    /// `ControlYourCommanderCondition`: you control a commander on the battlefield
    ControlCommander,
    /// `FreerunningAbility`: you dealt combat damage to a player this turn with an Assassin
    Freerunning,
    /// `SuspendedCondition`: source is suspended in exile
    Suspended,
    /// `TopLibraryCardTypeCondition`: top card of your library has `card_type`
    TopLibraryCardType {
        card_type: CardType,
    },
    /// `CardsInHandCondition(..., TargetController.EACH_PLAYER)`: every player's hand size compares to `n`
    EachPlayerCardsInHand {
        cmp: Cmp,
        n: i32,
    },
    /// `AdamantCondition.COLORLESS`: at least `n` colorless mana was spent to cast the source
    ColorlessManaSpent {
        n: u32,
    },
    /// `ProwlAbility`: you dealt combat damage to a player this turn with a creature sharing a subtype with source
    Prowl,
    /// `PairedCondition`: whether this permanent is paired via soulbond
    Paired,
    /// `SoulbondAbility.checkInterveningIfClause`
    SoulbondSelfCanPair,
    /// `SoulbondEntersOtherAbility.checkInterveningIfClause`
    SoulbondOtherCanPair,
    /// `FlippedCondition`: whether the source permanent is flipped
    Flipped,
    /// `TwoOrMoreOpponentsCondition`: you have two or more opponents still in the game
    TwoOrMoreOpponents,
    /// `ControlACommanderCondition`: you control a commander on the battlefield (yours or an opponent's)
    ControlACommander,
    /// legacy always-false placeholder
    Never,
    /// `OpponentControlsMoreCondition`: an opponent controls more permanents of the filter than you
    OpponentControlsMore {
        filter: Filter,
    },
    /// `OpponentHasMoreLifeCondition`
    OpponentMoreLife,
    /// `OpponentHasMoreCardsInHandCondition`
    OpponentMoreCards,
    /// `HellbentCondition` (`n` 0), `HeckbentCondition` (`n` 1): you have at most `n` cards in hand
    CardsInHandAtMost {
        n: usize,
    },
    /// it's your first, second or third turn of the game (two players: your turns alternate)
    StartingTown,
    /// a value compared with `n` (`FormidableCondition`: your creatures' total power, eight or more)
    Value {
        of: Amount,
        cmp: Cmp,
        n: i32,
    },
    /// the source spell was cast from the zone ("graveyard", "hand"), or the source permanent entered as a spell
    /// cast from there (`CastFromGraveyardSourceCondition`, `CastFromHandSourcePermanentCondition`)
    CastFrom {
        zone: String,
    },
    /// an opponent has `n` or more poison counters (`CorruptedCondition`)
    OpponentPoison {
        n: i32,
    },
    /// another creature with flying entered the battlefield under your control this turn (`Flying Drone`)
    AnotherFlyingEnteredThisTurn,
    /// you attacked with a creature of `subtype` this turn (`Thaumaton Torpedo`)
    AttackedWithSubtypeThisTurn {
        subtype: String,
    },
    /// your starting deck has at least `n` cards (`Whtz, the Bibliophile`)
    StartingDeckAtLeast {
        n: usize,
    },
    /// before combat or during combat before blockers are declared (`BerserkersFrenzyCondition`)
    BeforeBlockersOrBeforeCombat,
    /// the creature sacrificed to pay this ability's cost matches `filter` (`SacrificedWasCondition`: `Lyzolda`)
    SacrificedCostMatches {
        filter: Filter,
    },
    /// one or more players being attacked are poisoned (`NornsDecreeCondition`: `Norn's Decree`)
    AttackedPlayerPoisoned,
    /// an opponent has `n` or more cards in their graveyard (`CardsInOpponentGraveyardCondition`)
    OpponentGraveyard {
        n: usize,
    },
    /// a nonland permanent left the battlefield this turn or a spell was warped this turn (`VoidCondition`)
    Void,
    /// an Equipment is attached to the source (`EquippedSourceCondition`)
    SourceEquipped,
    /// the source permanent is tapped (`v`) or untapped (`SourceTappedCondition`)
    SourceTappedIs {
        v: bool,
    },
    /// the source (or it as it last was on the battlefield) passes the filter (`SourceMatchesFilterCondition`)
    SourceMatches {
        filter: Filter,
    },
    /// the permanent the source is attached to passes the filter (`AttachedToMatchesFilterCondition`)
    AttachedMatches {
        filter: Filter,
    },
    /// `BoxingRingCondition`: you control a creature that fought this turn
    ControlledCreatureFoughtThisTurn,
    /// `AradeshEnlistedCondition`: the attacking creature enlisted a creature this combat
    AttackerEnlistedThisCombat,
    /// `TargetWasAttackingCondition`: the first target (or its LKI on the battlefield) was attacking
    TargetWasAttacking,
    /// `OnceUponATimeCondition`: you have cast no spells this game yet
    FirstSpellCastGame,
    /// `FacedDilemmaCondition`: you have faced a dilemma this turn (CR 700.17)
    FacedDilemma,
    /// `OpponentSearchesLibCondition`: an opponent searched their own library this turn
    OpponentSearchedLibraryThisTurn,
    /// `CobraTrapCondition`: a noncreature permanent you controlled was destroyed this turn by an opponent's spell or ability
    NoncreatureDestroyedByOpponentThisTurn,
    /// `SummoningTrapCondition`: a creature spell you cast this turn was countered by an opponent's spell or ability
    CreatureSpellCounteredByOpponentThisTurn,
    /// `KianneCorruptedMemoryOddCondition` / `EvenCondition`: source permanent's power is odd (`odd = true`) or even
    SourcePowerParity {
        odd: bool,
    },
    /// `LaboratoryDrudgeCondition`: you cast a spell from a graveyard or activated an ability of a card in a graveyard this turn
    UsedGraveyardThisTurn,
    /// `VampireNocturnusCondition`: top card of your library has `color`
    TopLibraryCardHasColor {
        color: Color,
    },
    /// `IzzetGeneratoriumCondition`: you paid or lost at least `n` energy this turn
    EnergySpentOrLostThisTurnAtLeast {
        n: i32,
    },
    /// `StrengthTestingHammerCondition`: attached creature has greatest power (or tied) among creatures on battlefield
    AttachedGreatestPower,
    /// `ThirstingAxeCondition`: attached creature dealt combat damage to a creature this turn (matches XMage)
    AttachedDealtCombatDamageToCreatureThisTurn,
    /// `ChecksAndBalancesCondition`: at least `n` living players in the game
    PlayersInGameAtLeast {
        n: usize,
    },
    /// `RasputinDreamweaverCondition`: source permanent started this turn untapped
    SourceStartedTurnUntapped,
    /// `ChurningReservoirCondition`: an oil counter was removed or a permanent you controlled with an oil counter died this turn
    OilRemovedOrDiedThisTurn,
    /// `SyrixCarrierOfTheFlameCondition`: a creature card left your graveyard this turn
    CreatureCardLeftYourGyThisTurn,
    /// `AvengeCondition`: a player attacked you during their last turn
    PlayerAttackedYouLastTurn,
    /// `KagachiVengefulKamiCondition`: the opponent dealt combat damage attacked you during their last turn
    DamagedPlayerAttackedYouLastTurn,
    /// `MarchesaResoluteMonarchCondition`: you haven't been dealt combat damage since your last turn
    NotCombatDamagedSinceLastTurn,
    /// `TheSpaceFamilyGoblinsonCondition`: you rolled at least `n` dice this turn
    DiceRolledThisTurnAtLeast {
        n: usize,
    },
    /// `AlchemistsTalentCondition`: triggering `cast_spell` had Treasure mana spent to cast it
    CastSpellPaidByTreasure,
    /// `SpinyStarfishCondition`: source permanent regenerated at least once this turn
    SourceRegeneratedThisTurn,
    /// `KeeperOfTheMindCondition`: an opponent has at least `diff` more cards in hand than `you`
    OpponentHasMoreCardsInHand {
        diff: usize,
    },
    /// `BlockedOrBeenBlockedSinceYourLastUpkeepCondition`: source blocked or was blocked since your last upkeep
    SourceBlockedOrBeenBlockedSinceLastUpkeep,
    /// `NightmaresAndDaydreamsCondition`: any player's graveyard has at least `n` cards
    AnyGraveyardAtLeast {
        n: usize,
    },
    /// `SurgeEngineCondition`: source permanent doesn't have defender
    SourceDoesntHaveDefender,
    /// `JaceRealitySculptorLoyaltyCondition`: total loyalty counters among Jace planeswalkers you control >= `n`
    JaceLoyaltyAtLeast {
        n: i32,
    },
    /// `MirkwoodTrapperCondition`: no attacking creature is attacking you
    NoCreatureAttackingYou,
    /// `AttachedAttackedOrBlockedSinceYourLastUpkeepCondition` (`Shape of the Wiitigo`)
    AttachedAttackedOrBlockedSinceLastUpkeep,
    /// `SpiderMan2099Condition`: you played a land or cast a spell this turn from anywhere other than your hand
    PlayedOrCastFromNonHandThisTurn,
}

/// Which objects a filter takes: those every predicate holds for. An empty filter takes everything.
/// What a `CopyApplier` does to the copy's blueprint (`CopyPermanentEffect`): types added or taken away and abilities
/// added, which stay part of what's copied (707.9b), and its "enters with" counters, which a copy of the copy doesn't
/// get again (`isCopyOfCopy`, 707.9e: Spark Double, Altered Ego)
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyApplierDef {
    #[serde(default)]
    pub add_supertypes: Vec<String>,
    #[serde(default)]
    pub remove_supertypes: Vec<String>,
    #[serde(default)]
    pub add_card_types: Vec<CardType>,
    /// abilities the copy has (`AbilityCopyApplier`)
    #[serde(default)]
    pub abilities: Vec<AbilityDef>,
    /// the copy's name instead (`blueprint.setName`: Chameleon, Master of Disguise)
    #[serde(default)]
    pub name: Option<String>,
    /// unless it copies a copy: these if it's a creature (Moritte's changeling)
    #[serde(default)]
    pub creature_abilities: Vec<AbilityDef>,
    /// unless it copies a copy: it enters with these counters (`EntersBattlefieldAbility(AddCountersSourceEffect)`)
    #[serde(default)]
    pub counters: Vec<CopyCounterDef>,
    /// remove characteristic-defining power/toughness abilities (`blueprint.removePTCDA()`)
    #[serde(default)]
    pub remove_ptcda: bool,
    /// modified base power (`blueprint.getPower().setModifiedBaseValue(n)`)
    #[serde(default)]
    pub power: Option<i32>,
    /// modified base toughness (`blueprint.getToughness().setModifiedBaseValue(n)`)
    #[serde(default)]
    pub toughness: Option<i32>,
    /// clear all card types before adding `add_card_types` (`blueprint.removeAllCardTypes()`)
    #[serde(default)]
    pub remove_all_card_types: bool,
    /// remove all subtypes that are not artifact subtypes (`MachineGodsEffigyApplier`)
    #[serde(default)]
    pub keep_only_artifact_subtypes: bool,
    /// add vanishing N if the blueprint does not already have vanishing (`FleshDuplicateCopyApplier`)
    #[serde(default)]
    pub vanishing_if_missing: Option<i32>,
    /// set base P/T to `(proto, full)` based on whether the entering permanent is prototyped (`HulkingMetamorph`)
    #[serde(default)]
    pub prototype_pt: Option<(i32, i32)>,
    /// `VizierOfManyFacesCopyApplier`: if embalmed, clear mana cost, set white, add Zombie
    #[serde(default)]
    pub vizier_of_many_faces: bool,
}

/// An applier's "enters with" counters: `counter` (or the X it was cast with of them), if the copy is of
/// `if_type` and (with `if_controlled`) the copied permanent was the copier's controller's
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyCounterDef {
    pub counter: CounterDef,
    /// the X it was cast with in place of the counter's count
    #[serde(default)]
    pub x: bool,
    #[serde(default)]
    pub if_type: Option<CardType>,
    #[serde(default)]
    pub if_controlled: bool,
    #[serde(default)]
    pub rule: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Filter(pub Vec<Pred>);

impl Filter {
    pub fn of(preds: Vec<Pred>) -> Filter {
        Filter(preds)
    }

    pub fn creatures() -> Filter {
        Filter(vec![Pred::Type { t: CardType::Creature }])
    }
}

/// Counters an effect puts on a permanent: `CounterType.P1P1.createInstance(2)`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CounterDef {
    pub name: String,
    pub amount: i32,
}

/// A token's characteristics, read from its Java token class.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct TokenDef {
    pub name: String,
    /// its Java class (`mage.game.permanent.token`), whose view and images the views use
    #[serde(default)]
    pub class: String,
    pub types: Vec<CardType>,
    #[serde(default)]
    pub colors: Vec<Color>,
    #[serde(default)]
    pub subtypes: Vec<String>,
    /// legendary (Cragflame)
    #[serde(default)]
    pub supertypes: Vec<String>,
    #[serde(default)]
    pub power: i32,
    #[serde(default)]
    pub toughness: i32,
    #[serde(default)]
    pub abilities: Vec<AbilityDef>,
    #[serde(default)]
    pub all_creature_types: bool,
    /// a planeswalker token's starting loyalty
    #[serde(default)]
    pub loyalty: Option<i32>,
    /// its images per set (`TokenRepository`): making one picks an image at random from its source's set's, or
    /// else from all of them, when there are two or more
    #[serde(default)]
    pub images: std::collections::BTreeMap<String, u32>,
    /// a double-faced token's back face, what it transforms into (`TokenImpl.backFace`)
    #[serde(default)]
    pub back: Option<Box<TokenDef>>,
    /// its mana cost, when the token class sets one (`manaCost = new ManaCostsImpl<>("{1}{G}")`)
    #[serde(default)]
    pub cost: String,
}

impl TokenDef {
    /// How many images creating this token from a card of `set` picks among.
    pub fn image_choices(&self, set: &str) -> u32 {
        match self.images.get(set) {
            Some(n) => *n,
            None => self.images.values().sum(),
        }
    }

    pub fn card(&self) -> CardDef {
        let mut cost =
            if self.cost.is_empty() { ManaCost::default() } else { ManaCost::parse(&self.cost).unwrap_or_default() };
        if self.cost.trim().is_empty() {
            cost.unpayable = true;
        }
        CardDef {
            set: String::new(),
            name: self.name.clone(),
            cost,
            types: self.types.clone(),
            subtypes: self.subtypes.clone(),
            supertypes: self.supertypes.clone(),
            colors: self.colors.clone(),
            power: self.power,
            toughness: self.toughness,
            abilities: self.abilities.clone(),
            spell: SpellDef::default(),
            loyalty: self.loyalty,
            defense: None,
            all_creature_types: self.all_creature_types,
            adventure: None,
            back: None,
            transform_back: self.back.as_ref().map(|b| Arc::new(b.card())),
            omen: false,
            aftermath: false,
            fused: false,
            prepare: None,
            room: Vec::new(),
            printed_cost: None,
            hints: Vec::new(),
            hint_abilities: Vec::new(),
        }
    }
}

fn yes() -> bool {
    true
}

/// Costs of an activated ability, named after the Java cost classes.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "class")]
pub enum CostDef {
    ManaCost {
        cost: String,
    },
    /// `{X}` payable only with mana of `color` (`VariableManaCost.setColorFilter`)
    ColoredXCost {
        color: Color,
    },
    /// mill `amount` cards (only with that many in the library)
    MillCardsCost {
        amount: usize,
    },
    /// a custom cost class written in Rust (`Handler::pay_cost`)
    CardCost {
        handler: crate::rules::cards::PayCostHandler,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        filters: Vec<Filter>,
    },
    TapSourceCost,
    /// `TapAttachedCost`: tap the permanent this Aura/Equipment is attached to
    TapAttachedCost,
    /// `ExileXFromYourGraveCost`: exile X matching cards from your graveyard
    ExileXFromYourGraveCost {
        filter: Filter,
    },
    /// `TapVariableTargetCost`: tap X matching permanents you control
    TapVariableTargetCost {
        filter: Filter,
    },
    /// `{Q}`: untap the source permanent (`UntapSourceCost`)
    UntapSourceCost,
    /// exert this: it doesn't untap during its controller's next untap step
    ExertSourceCost,
    SacrificeSourceCost,
    /// sacrifice the Aura or Equipment granting this ability (`SacrificeAttachmentCost`)
    SacrificeAttachmentCost,
    /// unattach the Equipment granting this ability (`UnattachCost`)
    UnattachCost,
    /// exile the Aura or Equipment granting this ability (`ExileAttachmentCost`)
    ExileAttachmentCost,
    /// return this permanent to its owner's hand (`ReturnToHandFromBattlefieldSourceCost`)
    ReturnToHandFromBattlefieldSourceCost,
    /// put (or remove) loyalty counters on the source
    PayLoyaltyCost {
        amount: i32,
    },
    /// `-X:` (`PayVariableLoyaltyCost`): X announced before the targets, up to its loyalty, then removed
    PayVariableLoyaltyCost,
    /// sacrifice a permanent of the filter you control (chosen as the cost is paid)
    SacrificeTargetCost {
        filter: Filter,
        #[serde(default = "one")]
        amount: usize,
    },
    /// exile a permanent of the filter you control (`ExileTargetCost` of a `TargetControlledPermanent`, chosen as
    /// the cost is paid; not into the source's exile zone: `withSourceExileZone(false)`)
    ExileTargetCost {
        filter: Filter,
    },
    /// exile `amount` permanents of the filter you control (`ExileTargetCost` of `TargetControlledPermanent(n, n, filter)`)
    ExileTargetsCost {
        filter: Filter,
        amount: usize,
    },
    /// an additional cost: you may sacrifice any number of the filter's permanents, chosen as it's paid
    /// (`TargetSacrifice(0, MAX)`); when you do, copy the spell for each (Plumb the Forbidden's own cost class)
    SacrificeAnyNumberCopyCost {
        filter: Filter,
    },
    /// (`new SacrificeTargetCost(new TargetSacrifice(0, Integer.MAX_VALUE, filter))`): sacrifice any number without
    /// announcing X first (Devouring Rage, Corpse Cobble, Devouring Greed, Sword of the Ages)
    SacrificeAnyNumberCost {
        filter: Filter,
    },
    /// an additional cost: sacrifice any number (X, announced as the spell is cast) of the filter's permanents
    SacrificeXTargetCost {
        filter: Filter,
        #[serde(default)]
        min: usize,
    },
    /// tap X untapped permanents of the filter you control, X announced (Merchant's Dockhand); the ability's X
    TapXTargetCost {
        filter: Filter,
    },
    /// remove X counters of the kind from the source, X announced with the other X costs, from `min` up to the
    /// counters it has (`RemoveVariableCountersSourceCost`); the ability's X
    RemoveXCountersSourceCost {
        counter: String,
        #[serde(default)]
        min: i32,
    },
    /// pay X life (`PayVariableLifeCost`), X announced with the other X costs
    PayVariableLifeCost {
        #[serde(default)]
        additional: bool,
    },
    /// pay X `{E}` (`PayVariableEnergyCost`), X announced with the other X costs
    PayVariableEnergyCost,
    /// discard X cards matching `filter` (`DiscardXTargetCost`), X announced with the other X costs
    DiscardXTargetCost {
        filter: Filter,
        #[serde(default)]
        random: bool,
        #[serde(default)]
        additional: bool,
    },
    /// tap `amount` permanents of the filter you control (chosen, not targeted)
    TapTargetCost {
        filter: Filter,
        amount: usize,
    },
    /// untap `amount` tapped permanents of the filter you control (`UntapTargetCost`: Halo Fountain)
    UntapTargetCost {
        filter: Filter,
        amount: usize,
    },
    /// crew: tap any number of other untapped creatures you control with total power `value` or more
    CrewCost {
        value: i32,
    },
    /// saddle: tap any number of other untapped creatures you control with total power `value` or more
    /// (`SaddleCost`)
    SaddleCost {
        value: i32,
    },
    /// exile the source
    ExileSourceCost,
    /// exile this card from your graveyard
    ExileSourceFromGraveCost,
    /// exile this card from your hand
    ExileSourceFromHandCost,
    /// reveal this card from your hand (`RevealSourceFromYourHandCost`)
    RevealSourceFromHandCost,
    /// reveal the secretly chosen opponent (`RevealSecretOpponentCost`: `Emissary of Grudges`, `Guardian Archon`, `Stalking Leonin`)
    RevealSecretOpponentCost,
    /// put a card an opponent owns from exile into its owner's graveyard (the processors' `Ingest` payoff)
    ExileOpponentsCardFromExileToGraveyardCost,
    /// remove counters from the source
    RemoveCountersSourceCost {
        counter: CounterDef,
    },
    /// an activated ability's cost adjuster that reduces it (`CostAdjuster.reduceCost`): {1} less for each of
    /// `amount` ("for each creature card in your graveyard"), while `condition` holds; nothing to pay
    CostAdjusterReduction {
        amount: Amount,
        #[serde(default)]
        condition: Option<Condition>,
    },
    /// `CostAdjuster` increasing generic mana cost by `amount` while `condition` holds (`Loreseeker's Stone`,
    /// `Hurkyl's Final Meditation`); nothing to pay
    CostAdjusterIncrease {
        amount: Amount,
        #[serde(default)]
        condition: Option<Condition>,
    },
    /// `CostAdjuster` reducing mana cost by `mana` (colored + generic) while `condition` holds (`Kami of Jealous Thirst`)
    CostAdjusterManaReduction {
        mana: String,
        #[serde(default)]
        condition: Option<Condition>,
    },
    /// target-dependent `CostAdjuster` reducing generic mana cost based on chosen targets (or max over legal targets
    /// when checking playable: `Belt of Giant Strength`, `Dragonfire Blade`, `Warrior's Blades`, `Raft Security Officer`,
    /// `Wayta, Trainer Prodigy`)
    CostAdjusterTargetReduction {
        kind: String,
    },
    /// `ImprintedManaValueXCostAdjuster`: sets X to the mana value of the card exiled with `{this}` (unpayable if none)
    ImprintedManaValueXCost,
    /// `VoodooDollAdjuster`: sets `{X}{X}` mana cost to `{2 * pin counters on source}`
    PinCountersXXCost,
    /// `OpenTheWayCostAdjuster`: caps X to the number of living players in the game
    MaxXPlayers,
    /// `RemoveCountersSourceCost(amount)`: remove `amount` counters of any kinds from the source
    RemoveAnyCountersSourceCost {
        amount: i32,
    },
    /// `RemoveAllCountersSourceCost`: remove all counters of `counter` from source; X is the count removed
    RemoveAllCountersSourceCost {
        counter: String,
    },
    /// put counters on the source (Mazemind Tome's page counters)
    PutCountersSourceCost {
        counter: CounterDef,
    },
    /// `RemoveCounterCost(target, counter, amount)`: remove `amount` counters (of `counter`, or any kind when empty)
    /// from among up to `max` permanents matching `filter`
    RemoveCountersFromAmongCost {
        filter: Filter,
        #[serde(default)]
        counter: String,
        amount: i32,
        max: usize,
        /// when false (default), restricts to permanents controlled by the paying player; when true, `filter` decides
        #[serde(default)]
        any_controller: bool,
    },
    /// return an unblocked attacker you control to its owner's hand (ninjutsu)
    ReturnAttackerToHandTargetCost,
    /// exile this many other cards of the filter from your graveyard (escape; `ExileFromGraveCost`)
    ExileFromGraveCost {
        amount: usize,
        #[serde(default)]
        filter: Filter,
    },
    /// sacrifice one creature of each color in `colors` (`TargetSacrificeCreatureEachColor`, Alara Heralds)
    SacrificeCreatureEachColorCost {
        colors: Vec<Color>,
    },
    /// remove X counters of `counter` (or any kind if empty) from among controlled permanents matching `filter`
    RemoveVariableCountersTargetCost {
        filter: Filter,
        #[serde(default)]
        counter: String,
        #[serde(default)]
        min: usize,
    },
    /// exile `amount` cards of the filter from a single graveyard (`ExileFromGraveCost(TargetCardInASingleGraveyard)`)
    ExileFromSingleGraveCost {
        amount: usize,
        #[serde(default)]
        filter: Filter,
    },
    /// exile between `min` and `max` cards of the filter from your graveyard (`ExileFromGraveCost` with range target)
    ExileRangeFromGraveCost {
        min: usize,
        max: usize,
        #[serde(default)]
        filter: Filter,
    },
    /// exile the top `amount` cards of your library (`ExileFromTopOfLibraryCost`)
    ExileFromTopOfLibraryCost {
        amount: usize,
    },
    /// an opponent gains `amount` life (`GainLifeOpponentCost`)
    GainLifeOpponentCost {
        amount: i32,
    },
    /// collect evidence `amount`: exile cards with total mana value `amount` or greater from your graveyard
    /// station: tap another untapped creature you control (its power is read as the ability resolves)
    StationCost,
    /// craft with materials (`CraftCost`): exile `min`..`max` of the filter from among other permanents you control
    /// and cards in your graveyard
    CraftCost {
        filter: Filter,
        min: usize,
        max: usize,
    },
    CollectEvidenceCost {
        amount: i32,
    },
    /// one of these, the player's choice when both can be paid
    OrCost {
        costs: Vec<CostDef>,
    },
    /// all of these paid together (used inside `OrCost`, e.g. Mirrodin Shards' "{3}, {T} or {W}, {T}")
    CompositeCost {
        costs: Vec<CostDef>,
    },
    /// discard a card of the filter
    DiscardCardCost {
        #[serde(default)]
        filter: Filter,
        /// how many (Cathartic Reunion's two)
        #[serde(default = "one")]
        amount: usize,
        /// cards with different names (Ormos, Archive Keeper's `OrmosArchiveKeeperTarget`)
        #[serde(default)]
        different_names: bool,
        /// discard at random (`new DiscardCardCost(true)`)
        #[serde(default)]
        random: bool,
    },
    /// reveal between `min` and `max` cards of the filter from your hand; the number revealed is the ability's X
    /// (`RevealTargetFromHandCost`, `RevealTargetFromHandCostCount`)
    RevealTargetFromHandCost {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// `RevealDragonFromHandCost`: you may reveal a Dragon card from your hand; paid either way, and if you revealed
    /// one or control a Dragon as it's paid, the spell counts as kicked (`RevealedOrControlledDragonCondition`)
    RevealDragonFromHandCost,
    /// exile `amount` card(s) of the filter from your hand (not this one); with `set_x_from_cmc`, sets X on the stack
    /// to the total mana value of the exiled cards (the Shoals)
    ExileFromHandCost {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        amount: usize,
        #[serde(default)]
        set_x_from_cmc: bool,
    },
    PayLifeCost {
        amount: i32,
    },
    /// pay life equal to `amount` (`PayLifeCost(DynamicValue, ...)`)
    PayLifeDynamicCost {
        amount: Amount,
    },
    /// pay life equal to the source's power, at least 0 (`PayLifeCost(SourcePermanentPowerValue.NOT_NEGATIVE, …)`:
    /// Raubahn's and Phyrexian Fleshgorger's ward)
    PayLifeSourcePowerCost,
    /// pay {E} `amount` times: energy counters off the player
    PayEnergyCost {
        amount: i32,
    },
    /// harmonize: tapping the creature chosen to reduce the cost (`HarmonizeAbilityAdjuster`)
    HarmonizeCost,
    /// behold a permanent or card of a subtype: choose one you control, or reveal one from your hand
    BeholdCost {
        subtype: String,
    },
    /// `BeholdCost(subtype, amount)`: behold `amount` permanents/cards of `subtype` (`Kindle the Inner Flame`)
    BeholdMultipleCost {
        subtype: String,
        amount: usize,
    },
    /// `BeholdAndExileCost`: behold a permanent or card of a subtype, then exile it into the spell's exile zone (the
    /// permanent it becomes: its cards come back with `ReturnFromExileForSourceEffect`)
    BeholdAndExileCost {
        subtype: String,
    },
    /// discard this card (cycling)
    DiscardSourceCost,
    /// `DiscardHandCost`: discard your hand (always payable, even with none)
    DiscardHandCost,
    /// `ExileHandCost`: exile your hand (always payable, even with none)
    ExileHandCost,
    /// `SacrificeAllCost`: sacrifice all permanents you control matching `filter`
    SacrificeAllCost {
        filter: Filter,
    },
    /// forage: exile three cards from your graveyard or sacrifice a Food, then "whenever you forage" triggers
    ForageCost,
    /// blight N: N -1/-1 counters on a creature you control (`BlightCost`, chosen, not targeted)
    BlightCost {
        amount: i32,
    },
    /// waterbend N: {N}, each untapped artifact or creature you tap paying {1} of it (`WaterbendCost`)
    WaterbendCost {
        amount: u32,
    },
    /// waterbend {X}: choose X >= min, tap up to X artifacts/creatures, pay remaining generic (`WaterbendXCost`)
    WaterbendXCost {
        #[serde(default)]
        min: usize,
    },
    /// return `amount` cards matching `filter` from your graveyard to your hand (`ReturnToHandFromGraveyardCost`)
    ReturnToHandFromGraveyardCost {
        filter: Filter,
        #[serde(default = "one")]
        amount: usize,
    },
    /// return `amount` permanents of the filter you control to their owner's hand
    /// (`ReturnToHandChosenControlledPermanentCost`, chosen, not targeted)
    ReturnToHandChosenControlledPermanentCost {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        amount: usize,
    },
    /// mana source filter attached to an alternative mana cost (`cost.setSourceFilter(filter)`: Security Rhox)
    ManaSourceFilterCost {
        filter: Filter,
    },
    /// teamwork `value`: tap creatures with total power >= `value`, firing `Trigger::TappedForTeamwork`
    TeamworkCost {
        value: i32,
    },
    /// `PhantasmalSphere`: pay `{1}` for each `counter` on source permanent
    DynamicGenericPerCounterCost {
        counter: String,
    },
    /// `RavenousWampaSacrificeTargetCost`: sacrifice a permanent matching `filter` and record its toughness on source
    SacrificeAndRememberToughnessCost {
        filter: Filter,
    },
    /// `CallerOfTheHuntAdjuster`: as an additional cost to cast, choose a creature type (stored in `chosen_type`)
    ChooseCreatureTypeCost,
    /// `PhyrexianPurgeCostAdjuster`: pay `per` life for each chosen target
    PayLifePerTargetCost {
        per: i32,
    },
    /// `UrgentNecropsyAdjuster`: collect evidence equal to the total mana value of the chosen target permanents
    CollectEvidenceTargetsTotalMvCost,
    /// `TargetSacrifice(0, 1, filter)` (Voltage Surge): optionally sacrifice a matching permanent you control
    OptionalSacrificeTargetCost {
        filter: Filter,
    },
    /// `ThroneOfEldraineAdjuster`: spend only mana of the source permanent's chosen color
    ManaChosenColorOnlyCost,
    /// `SacrificeAttachedCost`: sacrifice the permanent this aura/equipment is attached to (`Curse Artifact`)
    SacrificeAttachedCost,
    /// `PayEnergyCost(TargetManaValue.CARD, ...)`: pay energy equal to the target card's mana value (`Jolted Awake`)
    PayEnergyTargetMvCost,
    /// `DynamicValueGenericManaCost(TargetManaValue.CARD, "{X}")`: pay generic mana equal to the target card's mana value (`Relentless Dead`)
    PayManaTargetMvCost,
    /// Activation condition attached as a cost (`Jace, Reality Sculptor`'s conditional loyalty ability)
    RequireConditionCost {
        condition: Condition,
    },
    /// `maxActivationsPerGame = 1` on this object (`Surge Engine`)
    OncePerGameCost,
    /// `LimitedTimesPerTurnActivatedManaAbility`: at most once each turn on this object (`Foraging Wickermaw`)
    OncePerTurnCost,
    /// `FugitiveCodebreakerDisguiseAbility`: reduces TurnFaceUp generic mana cost by instant/sorcery cards in your graveyard
    ReduceTurnFaceUpByInstSorcGyCost,
    /// `SacrificeXManaValueCost`: announce X and sacrifice a controlled permanent matching `filter` with mana value X (`Nahiri's Sacrifice`)
    SacrificeXManaValueCost {
        filter: Filter,
    },
    /// `JaradGolgariLichLordTarget`: sacrifice a Swamp and a Forest
    SacrificeSwampAndForestCost,
    /// `ScrapWelderCost`: announce X and sacrifice an artifact with mana value X
    SacrificeArtifactXCost,
    /// `InfernalHarvestAdditionalCost`: announce X and return X Swamps you control to their owner's hand
    ReturnXSwampsCost,
    /// `WeightOfConscienceTarget`: tap two untapped creatures you control that share a creature type
    TapTwoSharedCreatureTypeCost,
    /// `RevealVariableBlackCardsFromHandCost` (`Martyr of Bones`): reveal X black cards from hand
    RevealXBlackCardsFromHandCost,
    /// `SidisiRegentOfTheMireCost`: announce X and sacrifice another creature you control with mana value X
    SacrificeOtherCreatureXCost,
    /// `SpoilsOfWarXCost`: choose opponent, X = artifact/creature cards in their graveyard
    SpoilsOfWarXCost,
    /// `BargainingTableXCost`: choose opponent, X = cards in their hand
    BargainingTableXCost,
    /// `MossbridgeTrollCost`: tap any number of other untapped creatures you control with total power >= `min_power`
    TapOtherCreaturesPowerAtLeastCost {
        min_power: i32,
    },
    /// `KnollspineInvocationDiscardCost`: choose a card in hand, X = its mana value, discard it
    DiscardCardWithManaValueXCost,
    /// `TransmutationFontTarget`: sacrifice three artifact tokens you control with different names
    SacrificeThreeDifferentNameArtifactTokensCost,
    /// `NethergoyfTarget`: exile any number of other cards from your graveyard with 4+ card types among them
    ExileGraveFourCardTypesCost,
    /// `MarathWillOfTheWildRemoveCountersCost`: announce X >= 1 and remove X +1/+1 counters from `{this}`
    RemoveXPlusOneCountersSourceNonZeroCost,
    /// `CloseEncounterCost`: choose a creature you control or warped creature card in exile (`item.x = power`)
    CloseEncounterChooseCreatureCost,
    /// `CaptainAmericaFirstAvengerUnattachCost`: unattach an Equipment from `{this}` (`item.x = mana_value`)
    UnattachEquipmentCost,
    /// `ExileTargetsTotalManaValueCost` (`Fabrication Foundry`): exile 1+ other controlled artifacts with total MV == X
    ExileOtherArtifactsTotalMvXCost,
    /// `AlaniaDivergentStormCost`: target opponent draws a card
    TargetOpponentDrawsCardCost,
    /// `TheCapitolineTriadCost`: exile historic cards from your graveyard with total mana value 30 or greater
    ExileHistoricGraveTotalMv30Cost,
    /// `AraumiOfTheDeadTideCost`: exile cards from your graveyard equal to number of opponents
    ExileGraveCardsPerOpponentCost,
    /// `ExileTargetCost(TargetControlledPermanent(filter))`: exile a permanent you control matching filter (Food Chain)
    ExileControlledPermanentCost {
        filter: Filter,
    },
    /// `MerseineCost`: pay enchanted creature's mana cost
    PayEnchantedManaCost,
    /// `KarplusanMinotaurCost`: flip a coin
    FlipCoinCost,
    /// `ThroneOfTheGrimCaptainTarget`: exile a Dinosaur, a Merfolk, a Pirate, and a Vampire from bf/graveyard
    ThroneGrimCaptainCraftCost,
    /// `BaronHelmutZemoBoastCost`: exile black cards from your graveyard with 15+ black mana symbols
    BaronHelmutZemoBoastCost,
    /// `AangMasterOfElementsCost`: transform source as a cost
    AangTransformSourceCost,
    /// `JestersScepterCost`: put a card exiled with source into owner's graveyard
    JestersScepterCost,
    /// `ObNixilisTheAdversaryCost`: optional sacrifice creature for Casualty X (fires reflexive copy trigger)
    ObNixilisCasualtyCost,
    /// `FishingPoleEffect`: tap Fishing Pole attached to source as an activation cost
    TapFishingPoleAttachmentCost,
    /// `CelestialReunionAbility`: optional additional cost to choose a creature type and behold two creatures of it
    CelestialReunionCost,
    /// `CharmedPendantAbility`: put top card of library into graveyard (recorded in `cost_exiled`)
    CharmedPendantCost,
    /// `EyeOfOjerTaqTarget`: exile two other permanents/graveyard cards sharing a card type
    EyeOfOjerTaqCraftCost,
    /// `RevealHandSourceControllerCost`: reveal your hand as an activation cost
    RevealHandCost,
    /// `LiquidFireAdditionalCost`: choose a number between `min` and `max` as an additional cost (stored in `item.x`)
    ChooseNumberAdditionalCost {
        min: i32,
        max: i32,
    },
    /// `BackFromTheBrinkCost`: exile a creature card from your graveyard and pay its mana cost, setting target pointer to it
    BackFromTheBrinkCost,
}

fn put_hand() -> PutCards {
    PutCards::Hand
}

/// Where cards go (Java's `PutCards`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PutCards {
    Hand,
    Graveyard,
    Battlefield,
    BattlefieldTapped,
    BattlefieldTappedAttacking,
    Exiled,
    TopAny,
    BottomAny,
    BottomRandom,
    /// on top of the library in a random order (`putCardsOnTopOfLibrary(cards, game, source, false)`)
    TopRandom,
    /// shuffled into the library (`shuffleCardsToLibrary`)
    Shuffle,
}

/// A number an effect uses: fixed, or Java's `DynamicValue` worked out as the effect happens.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Amount {
    Fixed(i32),
    Of(Value),
}

impl Amount {
    pub fn fixed(&self) -> Option<i32> {
        match self {
            Amount::Fixed(n) => Some(*n),
            Amount::Of(_) => None,
        }
    }
}

impl From<i32> for Amount {
    fn from(n: i32) -> Self {
        Amount::Fixed(n)
    }
}

/// Java's `DynamicValue`s, for the controller of the effect's source.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "v", rename_all = "snake_case", deny_unknown_fields)]
pub enum Value {
    /// a card's own `DynamicValue` class, written in Rust (`src/cards/`)
    Card {
        handler: crate::rules::cards::ValueHandler,
    },
    /// the X paid (`GetXValue`, `ManacostVariableValue`)
    X,
    /// the colors of mana spent to cast the source (`ColorsOfManaSpentToCastCount`: the spell, or the permanent it
    /// became)
    ColorsSpent,
    /// the mana spent to cast the source (`ManaSpentToCastCount`: the spell, or the permanent it became)
    ManaSpent,
    /// the number of times the source was kicked (`MultikickerCount`)
    KickedCount,
    /// number of other spells cast this turn (`ThrastaDynamicValue`)
    OtherSpellsCastThisTurn,
    /// for each two mana of this color spent to cast the source (`EachTwoManaSpentToCastValue`)
    EachTwoSpent {
        color: Color,
    },
    /// the number of creatures devoured as the source entered, multiplied by `factor` (`DevouredCreaturesCount`)
    DevouredCreatures {
        #[serde(default = "one_i32")]
        factor: i32,
    },
    /// the number of creatures that convoked the source spell (`ConvokedSourceCount`)
    ConvokedCount,
    /// the number of nonland cards revealed from the top of each player's library (`ParleyCount`)
    Parley,
    /// the number of attacking creatures (`AttacksWithCreaturesTriggeredAbility.VALUEKEY_NUMBER_ATTACKERS`)
    AttackersCount,
    /// permanents of the filter (`PermanentsOnBattlefieldCount`, `CreaturesYouControlCount`…)
    Permanents {
        filter: Filter,
    },
    /// `EnergySpentOrLostThisTurnCount`: total energy you paid or lost this turn (`Blaster Hulk`)
    EnergySpentOrLostThisTurn,
    /// `FacedDilemmaCount`: number of times you faced a dilemma this turn (CR 700.17)
    FacedDilemma,
    /// `TargetPermanentToughnessMinus1Value`: first target creature's toughness minus 1 (`Blood Lust`)
    TargetToughnessMinusOne,
    /// `TargetPermanentToughnessCount`: first target creature's toughness (`World War Hulk`)
    TargetToughness,
    /// cards in the controller's hand
    CardsInHand,
    /// cards in the active player's hand (`CardsInHandCondition` with `TargetController.ACTIVE`)
    ActivePlayerCardsInHand,
    /// cards in all players' hands (`CardsInAllHandsCount`: Werewolf of Ancient Hunger)
    CardsInAllHands,
    /// cards in the hand of the first target, a player (`CardsInTargetHandCount`: Toil // Trouble)
    TargetPlayerCardsInHand,
    /// the controller's speed (`ControllerSpeedCount`)
    Speed,
    /// distinct opponents you attacked directly this turn (`AttackedThisTurnOpponentsCount`)
    AttackedThisTurnOpponentsCount,
    /// distinct opponents you attacked directly this combat (`MeleeDynamicValue`)
    AttackedThisCombatOpponentsCount,
    /// `BlockingCreatureCount.BEYOND_FIRST * factor` (`RampageAbility`)
    BlockingCreaturesBeyondFirst {
        #[serde(default = "one_i32")]
        factor: i32,
    },
    /// cards of the filter in the controller's graveyard (every graveyard: `CardsInAllGraveyardsCount`)
    CardsInGraveyard {
        filter: Filter,
        #[serde(default)]
        all: bool,
    },
    /// the source's power (`SourcePermanentPowerValue`)
    SourcePower,
    /// `BlockingCreatureCount`: creatures blocking the source (or target attacker, or beyond the first)
    BlockingCreatureCount {
        #[serde(default)]
        target: bool,
        #[serde(default)]
        beyond_first: bool,
    },
    /// the source's toughness (`SourcePermanentToughnessValue`)
    SourceToughness,
    /// the number of times the source has mutated: the cards merged with it (`SourceMutatedCount`)
    SourceMutatedCount,
    /// the controller's life total (`ControllerLifeCount`)
    ControllerLife,
    /// the controller's life divided by `divisor` (`ControllerLifeDividedValue`)
    ControllerLifeDivided {
        divisor: i32,
    },
    /// the total power of the permanents of the filter
    TotalPower {
        filter: Filter,
    },
    /// the total toughness of the permanents of the filter (The Pride of Hull Clade)
    TotalToughness {
        filter: Filter,
    },
    /// counters of a kind on the source while it's on the battlefield
    SourceCounters {
        counter: String,
    },
    /// counters of a kind on the controller (`CountersControllerCount`)
    PlayerCounters {
        counter: String,
    },
    /// minus a value (`-X`)
    Negative {
        of: Box<Amount>,
    },
    /// a value times a number
    Times {
        of: Box<Amount>,
        n: i32,
    },
    /// a value halved
    Half {
        of: Box<Amount>,
        /// rounded up (`HalfValue(value, true)`), else down
        #[serde(default)]
        up: bool,
    },
    /// a value plus a number
    Plus {
        of: Box<Amount>,
        n: i32,
    },
    /// card types among cards in all graveyards (`CardTypesInGraveyardCount.ALL`)
    CardTypesInGraveyards,
    /// card types among cards in the controller's opponents' graveyards (`CardTypesInGraveyardCount.OPPONENTS`)
    CardTypesInOpponentsGraveyards,
    /// cards exiled with the source while it's on the battlefield (`UnlicensedHearseValue`)
    ExiledWithSource,
    /// the greatest mana value among permanents of the filter (`GreatestAmongPermanentsValue`)
    GreatestManaValue {
        filter: Filter,
    },
    /// the greatest power among permanents of the filter, 0 if there are none (`GreatestAmongPermanentsValue`)
    GreatestPower {
        filter: Filter,
    },
    /// the greatest toughness among permanents of the filter, 0 if there are none (`GreatestAmongPermanentsValue`)
    GreatestToughness {
        filter: Filter,
    },
    /// cards the controller drew this turn
    CardsDrawn,
    /// life the controller gained this turn (`ControllerGainedLifeCount`)
    LifeGained,
    /// mana the controller spent on spells this turn (expend)
    ManaExpended,
    /// permanents the controller sacrificed this turn (`PermanentsSacrificedThisTurnCount.YOU`)
    SacrificedThisTurn,
    /// the total power, toughness or mana value of what the resolving spell or ability's costs sacrificed, as they
    /// last were on the battlefield (`SacrificeCostCreaturesPower`, `SacrificeCostCreaturesToughness`,
    /// `SacrificeCostManaValue.PERMANENT`)
    SacrificedPower,
    SacrificedToughness,
    SacrificedManaValue,
    /// the mana value of the resolving spell or ability's first target card (`TargetManaValue`)
    TargetManaValue,
    /// the permanents of the filter the resolving ability's first target player controls
    /// (`PermanentsTargetOpponentControlsCount`)
    TargetPlayerPermanents {
        filter: Filter,
    },
    /// total creatures controlled by all targeted players in target group 0 (`OfficiousInterrogationCount`)
    TargetedPlayersCreatureCount,
    /// number of Curses attached to the active player (`CurseOfSurveillanceValue`)
    CursesOnActivePlayer,
    /// number of opponents with three or more poison counters (`GlissasRetrieverAdjuster`)
    OpponentsCorrupted,
    /// opponents who lost life this turn (`PlayerLostLifeWatcher`)
    OpponentsLostLife,
    /// maximum life lost by an opponent this turn (`OpponentLostLifeCondition`)
    OpponentLifeLost,
    /// total counters of `counter` across permanents matching `filter` (`CountersCount`, `CountersOnPermanentsCondition`)
    CountersOnPermanents {
        counter: String,
        filter: Filter,
    },
    /// cards matching `filter` in the first target player's graveyard (`CardsInTargetPlayersGraveyardCount`)
    TargetPlayerGraveyardCards {
        filter: Filter,
    },
    /// maximum of two dynamic values (`MaximumDynamicValue`)
    Max {
        a: Box<Amount>,
        b: Box<Amount>,
    },
    /// amount of mana of `color` (or colorless when None) in controller's mana pool (`ManaTypeInManaPoolCount`)
    ManaInPool {
        #[serde(default)]
        color: Option<Color>,
    },
    /// sum of mana values of cards revealed to pay the resolving spell or ability's `RevealTargetFromHandCost`
    CostRevealedManaValue,
    /// the controller's devotion to a color (and `c2`, for two): its mana symbols among the mana costs of permanents
    /// they control, a hybrid symbol of both counted once
    Devotion {
        c: Color,
        #[serde(default)]
        c2: Option<Color>,
    },
    /// `TotalPermanentsManaValue`: sum of mana values of matching permanents on the battlefield
    TotalPermanentsManaValue {
        filter: Filter,
    },
    /// `ChromaCount`: sum of colored mana symbols (non-hybrid) of color `c` in mana costs of permanents you control
    Chroma {
        c: Color,
    },
    /// basic land types among lands the controller controls (`DomainValue.REGULAR`)
    Domain,
    /// Auras attached to the source (`AuraAttachedCount`)
    AurasAttached,
    /// Equipment attached to the source (`EquipmentAttachedCount`)
    EquipmentAttached,
    /// card types among cards in the controller's graveyard (`CardTypesInGraveyardCount.YOU`)
    CardTypesInYourGraveyard,
    /// creatures that died this turn, anyone's (`CreaturesDiedThisTurnCount`)
    CreaturesDied,
    /// Zuberas that died this turn (`ZuberasDiedDynamicValue`)
    ZuberasDied,
    /// Number of lands returned by `SweepEffect` (`SweepNumber`)
    SweepNumber,
    /// the controller's party: Clerics, Rogues, Warriors and Wizards they control, one of each, a creature counted
    /// for one type only (`PartyCount`)
    Party,
    /// colors among permanents of the filter (`ColorsAmongControlledPermanentsCount`)
    ColorsAmong {
        filter: Filter,
    },
    /// counters of every kind on the source, or on it as it last was on the battlefield (`CountersSourceCount.ANY`)
    SourceCountersAny,
    /// these values added up (`AdditiveDynamicValue`)
    Sum {
        xs: Vec<Amount>,
    },
    /// different powers among permanents of the filter (coven)
    DifferentPowers {
        filter: Filter,
    },
    /// differently named permanents of the filter, face-down ones (no name) left out
    /// (`DifferentlyNamedPermanentCount`)
    DifferentNames {
        filter: Filter,
    },
    /// instant and sorcery cards the controller owns in exile and in their graveyard
    /// (`InstantSorceryExileGraveyardCount`)
    InstantSorceryExileGraveyard,
    /// different mana values among the cards in the controller's graveyard (`DifferentManaValuesInGraveCondition`)
    DifferentManaValuesInGraveyard,
    /// nonland permanents that entered under the controller's control this turn (celebration)
    NonlandsEntered,
    /// permanent cards put into the controller's graveyard this turn (descend, `DescendedWatcher`)
    Descended,
    /// half the highest life total among opponents, rounded up (`Malignus`'s `HighestLifeTotalAmongOpponentsCount`)
    HalfHighestOpponentLife,
    /// controller's life total divided by `d`, floored at 0 (`PhyrexianPurgeTargetAdjuster`)
    ControllerLifeDiv {
        d: i32,
    },
    /// total mana value of cards exiled to pay this ability's `ExileFromGraveCost` (`NecropolisValue`)
    ExiledCostManaValue,
    /// `GluttonousHellkiteDynamicValue`: number of permanents sacrificed by source's `SacrificeAllEffect`, times `mult`
    SacrificedAllCount {
        #[serde(default = "one_i32")]
        mult: i32,
    },
    /// `StoneDrakeDynamicValue`: number of spells `you` have cast this turn
    ControllerSpellsCastThisTurn,
    /// `AncientCellarspawnValue`: `|cast_spell.mana_value - cast_spell.mana_spent|`
    CastSpellMvMinusManaPaid,
    /// `AdiposeOffspringValue`: sacrificed creature's toughness if emerged, else 1
    EmergeSacrificedToughness,
    /// `YunaGrandSummonerValue`: total counters on the permanent that died
    DiedCountersTotal,
    /// `TwiceDevouredGoblins`: count of devoured creatures with `subtype` times `factor`
    DevouredSubtypeCount {
        subtype: String,
        #[serde(default = "one_i32")]
        factor: i32,
    },
    /// `SarkhansScornValue`: number of turns `you` have begun this game
    TurnsBegun,
    /// `SpinyStarfishValue`: number of times source permanent regenerated this turn
    SourceRegeneratedCount,
    /// `LifestreamsBlessingValue`: greatest power among creatures controlled when source spell was cast (times `mult`, optionally only if cast from exile)
    CastGreatestPower {
        #[serde(default = "one_i32")]
        mult: i32,
        #[serde(default)]
        require_exile: bool,
    },
    /// `CataclysmicProspectingValue`: amount of mana from Deserts spent to cast source
    DesertManaSpent,
    /// `NikoDefiesDestinyValue.TWO`: twice the number of foretold cards you own in exile
    ForetoldInExileTimesTwo,
    /// `LightningStormCountCondition`: 3 plus number of charge counters on source
    ChargeCountersPlusThree,
    /// `ManaCacheValue`: number of untapped lands active player controls
    ActivePlayerUntappedLands,
    /// `BellBorcaSpectralSergeantValue`: greatest mana value among cards exiled face-up this turn
    BellBorcaMaxExiledMv,
    /// `BatColonyValue`: amount of mana from Caves spent to cast source
    CaveManaSpent,
    /// `SnowblindValue`: `-X` or `-min(X, toughness-1)` where X is snow lands of defending player (if attacking) or controller
    Snowblind {
        #[serde(default)]
        is_y: bool,
    },
    /// `ScarletSpiderBenReillyValue`: mana value of creature returned for web-slinging
    WebSlungMv,
    /// `CoramTheUndertakerValue`: greatest power among creature cards in all graveyards
    MaxCreaturePowerAllGraveyards,
    /// `VaziKeenNegotiatorNumberOfTokensCreated`: number of tokens with `subtype` you created this turn
    TokensCreatedSubtypeThisTurn {
        subtype: String,
    },
    /// `ViviensStampedeValue`: number of distinct players dealt combat damage this turn
    PlayersDealtCombatDamageThisTurn,
    /// `SeizeTheStormValue`: instant/sorcery cards in your graveyard plus flashback cards you own in exile
    SeizeTheStorm,
    /// `WolfOfDevilsBreachDiscardCostCardConvertedManaCount`: mana value of card discarded to pay the cost
    DiscardedCostManaValue,
}

/// One-shot effects, named after the Java effect classes.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "class", deny_unknown_fields)]
pub enum EffectDef {
    /// conditional mana an effect adds (`AddConditionalManaEffect` and its kin, resolving): what and how much,
    /// and what it can be spent on, as a `ConditionalManaAbility` (its costs unused)
    AddConditionalManaEffect {
        ability: Box<AbilityDef>,
    },
    /// "you may spend mana as though it were mana of any color" (Chromatic Orrery), only to cast spells of `filter`
    /// with `spells_only` (Oath of Nissa's planeswalker spells): the colored symbols of what its controller pays for
    /// take any mana (`AsThoughEffectType.SPEND_OTHER_MANA`)
    SpendManaAsAnyColorEffect {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        spells_only: bool,
        /// the abilities of a source of `filter` too (Vizier of the Menagerie's `applies(objectId)` is the object
        /// paid for, so a creature card's unearth)
        #[serde(default)]
        sources: bool,
    },
    /// a class a card declares for itself, written in Rust (`src/cards/`, docs/rust/Engine.md "Per-card handlers"),
    /// with the Java constructor's arguments as their source text and the Java the handler asked the transpiler for
    CardEffect {
        handler: crate::rules::cards::EffectHandler,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        tokens: Vec<TokenDef>,
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        filters: Vec<Filter>,
    },
    /// saddle's effect: this Mount becomes saddled until end of turn, if it's still on the battlefield
    SaddleEventEffect,
    /// embalm (a white Zombie) or eternalize (a black 4/4 Zombie): a token copy of the source card, with no mana cost
    EmbalmEffect {
        #[serde(default)]
        eternalize: bool,
    },
    /// encore: for each opponent, a token copy of the source card (exiled as the cost) that gains haste and attacks
    /// that opponent this turn if able; they're sacrificed at the beginning of the next end step
    EncoreEffect,
    /// scavenge: +1/+1 counters equal to the source card's power on the target creature
    ScavengeEffect,
    /// roll a d`sides` (`RollDiceEffect`)
    RollDiceEffect {
        sides: i32,
    },
    /// roll a d`sides` and run `effects` with `item.x = result` (`Ground Pounder`, `Netherese Puzzle-Ward`)
    RollDiceAndRunEffect {
        sides: i32,
        effects: Vec<EffectDef>,
    },
    /// roll a d`sides` (`RollDieWithResultTableEffect`): the result is `RandomUtil.nextInt(sides) + 1` from the
    /// game's random numbers, and the table's matching row's effects are done
    RollDieWithResultTableEffect {
        sides: i32,
        #[serde(default)]
        table: Vec<DieTableEntry>,
        #[serde(default)]
        modifier: Option<Amount>,
        #[serde(default)]
        ignore_lowest: u32,
    },
    /// `FractalToken.getEffect`: `amount` 0/0 Fractal tokens, then `value` +1/+1 counters on each one made
    FractalTokenEffect {
        amount: i32,
        value: Amount,
        token: TokenDef,
    },
    /// incubate: an Incubator token with `amount` +1/+1 counters (`IncubateEffect.doIncubate`)
    IncubateEffect {
        amount: i32,
        token: TokenDef,
    },
    /// impending's static: while it has a time counter, if it was cast for its impending cost, it isn't a creature
    /// (layer 4, `ImpendingAbilityTypeEffect`)
    ImpendingTypeEffect,
    /// you may cast a card of the filter from your hand without paying its mana cost
    /// (`CastFromHandForFreeEffect`: `CardUtil.castSpellWithAttributesForFree` over the hand)
    CastFromHandForFreeEffect {
        filter: Filter,
    },
    /// a static effect class written in Rust (continuous, replacement, cost, restriction, rule-modifying or
    /// as-though; `src/card_statics.rs`), with what the transpiler translated for it. In a static ability it lasts
    /// while the ability's source is on the battlefield; resolving as a one-shot effect, until the turn's cleanup.
    CardStatic {
        handler: crate::rules::cards::StaticHandler,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        filters: Vec<Filter>,
        #[serde(default)]
        abilities: Vec<AbilityDef>,
    },
    /// deals `amount` damage to the ability's target
    DamageTargetEffect {
        amount: Amount,
    },
    /// deals `amount` damage to the ability's target that can't be prevented (`DamageTargetEffect.withCantBePrevented()`)
    DamageTargetUnpreventableEffect {
        amount: Amount,
    },
    /// deals `amount` damage from the attachment granting this ability (`NinjasKunaiEffect`, `BlazingTorchEffect`,
    /// `RazorBoomerangEffect`) to the ability's target
    DamageTargetFromAttachedEffect {
        amount: i32,
    },
    /// the controller draws `amount` cards
    DrawCardSourceControllerEffect {
        amount: Amount,
    },
    /// the controller gains `amount` life
    GainLifeEffect {
        amount: Amount,
    },
    /// destroys the target permanent
    DestroyTargetEffect,
    /// counters the target spell
    CounterTargetEffect,
    /// `CounterTargetWithReplacementEffect(PutCards)`: counters the target spell and moves it there instead
    CounterTargetWithReplacementEffect {
        put_it: String,
    },
    /// `DamageEachOtherEffect`: source and target creature deal damage equal to their powers to each other (LKI safe)
    DamageEachOtherEffect,
    /// `PactEffect`: pay mana cost or lose the game
    PactEffect {
        cost: String,
    },
    /// `AddManaToManaPoolTargetControllerEffect`: add mana to the target player's (or target's controller's) pool
    AddManaToManaPoolTargetControllerEffect {
        colored: [u32; 5],
        colorless: u32,
        #[serde(default)]
        until_end_of_turn: bool,
    },
    /// the target creature gets +power/+toughness
    BoostTargetEffect {
        power: Amount,
        toughness: Amount,
        duration: Duration,
    },
    /// the targets switch their power and toughness (`SwitchPowerToughnessTargetEffect`, layer 7d: Crookclaw
    /// Transmuter)
    SwitchPowerToughnessTargetEffect {
        duration: Duration,
    },
    /// the source switches its power and toughness (`SwitchPowerToughnessSourceEffect`, layer 7d), while it's still
    /// the permanent it was
    SwitchPowerToughnessSourceEffect {
        duration: Duration,
    },
    /// the source gets +power/+toughness
    BoostSourceEffect {
        power: Amount,
        toughness: Amount,
        duration: Duration,
    },
    /// a static ability's effect: the permanents of `filter` its controller controls get +power/+toughness
    BoostControlledEffect {
        power: Amount,
        toughness: Amount,
        duration: Duration,
        filter: Filter,
        exclude_source: bool,
    },
    /// adapt N: N +1/+1 counters on the source if it has none
    AdaptEffect {
        amount: i32,
    },
    /// puts counters on the source
    /// "as this is turned face up, put these counters on it" (`AsTurnedFaceUpEffect`, a static that works face down)
    AsTurnedFaceUpEffect {
        counter: CounterDef,
    },
    AddCountersSourceEffect {
        counter: CounterDef,
        /// a number of counters worked out as it happens (the counter's own count when it's one); none when it's 0
        #[serde(default)]
        amount: Option<Amount>,
    },
    /// puts counters on the target permanent
    AddCountersTargetEffect {
        counter: CounterDef,
        /// how many, in place of the counter's own count
        #[serde(default)]
        value: Option<Amount>,
        /// on the ability's second target (`SecondTargetPointer`)
        #[serde(default)]
        second: bool,
    },
    /// removes one counter of the kind from the target
    RemoveCounterTargetEffect {
        counter: String,
    },
    /// the controller creates `amount` tokens; Kavaron Harrier's enter tapped and attacking and are sacrificed at end
    /// of combat
    /// Dark Salvation: the first target player creates X of the token, then the second target (up to one creature)
    /// gets -1/-1 until end of turn for each Zombie that player controls
    DarkSalvationEffect {
        token: TokenDef,
    },
    CreateTokenEffect {
        token: TokenDef,
        amount: Amount,
        #[serde(default)]
        tapped_and_attacking: bool,
        #[serde(default)]
        tapped: bool,
        /// attacking, untapped
        #[serde(default)]
        attacking: bool,
        #[serde(default)]
        sacrifice_at_end_of_combat: bool,
        /// Mobilize: sacrificed at the beginning of the next end step
        #[serde(default)]
        sacrifice_at_next_end_step: bool,
        #[serde(default)]
        haste_until_end_of_turn: bool,
        /// another token created with these (`withAdditionalTokens`)
        #[serde(default)]
        also: Option<TokenDef>,
        /// the other token types created by `withAdditionalTokens` (kept separate from `also` for old card JSON)
        #[serde(default)]
        additional_tokens: Vec<TokenDef>,
        /// then this Equipment is attached to it (`CreateTokenAttachSourceEffect`); true: if its controller wants
        #[serde(default)]
        attach_source: Option<bool>,
    },
    /// deals damage equal to the source's power (as it last was on the battlefield) to the target
    DamageTargetSourcePowerEffect,
    /// a Food token; two if the creature sacrificed to pay for it had toughness 4 or greater
    WitchsOvenEffect {
        token: TokenDef,
    },
    /// `effect` if the condition holds, otherwise `otherwise`
    ConditionalOneShotEffect {
        #[serde(default)]
        effect: Option<Box<EffectDef>>,
        #[serde(default)]
        otherwise: Option<Box<EffectDef>>,
        condition: Condition,
        /// more effects done when it holds (`.addEffect(…)`)
        #[serde(default)]
        also: Vec<EffectDef>,
    },
    /// deals `amount` damage to each player of `controller` ("opponent")
    DamagePlayersEffect {
        amount: Amount,
        controller: String,
    },
    /// sacrifices the source
    SacrificeSourceEffect,
    /// creates a one-shot delayed trigger that sacrifices `{this}` at the beginning of the next cleanup step
    /// (`SacrificeIfCastAtInstantTimeTriggeredAbility`)
    SacrificeSourceAtNextCleanupEffect,
    /// `{this}`'s controller sacrifices it, matching `source.1` or `source.1 + 1` for a spell-installed delayed trigger
    /// (`SacrificeSourceEffect(true)`)
    SacrificeSourceControllerEffect,
    /// a permanent's gift, from the trigger `GiftAbility` adds: "when this permanent enters, if the gift was
    /// promised, they draw a card" (the opponent gets the gift, `GiftType.applyGift`)
    GiveGiftEffect,
    /// the controller may pay `cost`; if they do, `effect`
    DoIfCostPaid {
        #[serde(default)]
        effect: Option<Box<EffectDef>>,
        cost: Vec<CostDef>,
        /// more effects done if it's paid (`.addEffect(…)`)
        #[serde(default)]
        also: Vec<EffectDef>,
        /// what's done if it isn't paid (Winternight Stories)
        #[serde(default)]
        otherwise: Vec<EffectDef>,
        /// false: paid without asking (`DoIfCostPaid(…, false)`)
        #[serde(default = "yes")]
        optional: bool,
        /// a `CompositeCost` of mana and another cost: the mana is paid first (`CompositeCost.pay`)
        #[serde(default)]
        mana_first: bool,
        /// false: `SacrificeSourceUnlessPaysEffect` doesn't roll back partial payments if cancelled
        #[serde(default = "yes")]
        rollback: bool,
    },
    /// the permanents of `filter` you control have `ability` (static), or gain it (resolving, until end of turn)
    GainAbilityControlledEffect {
        ability: Box<AbilityDef>,
        duration: Duration,
        filter: Filter,
        #[serde(default)]
        exclude_source: bool,
    },
    /// the target gains `ability`
    GainAbilityTargetEffect {
        ability: Box<AbilityDef>,
        duration: Duration,
    },
    /// the source has `ability` (static)
    GainAbilitySourceEffect {
        ability: Box<AbilityDef>,
        duration: Duration,
    },
    /// a static: the creatures of the filter lose the ability and can't have or gain it (Archetype of Imagination)
    CreaturesCantGetOrHaveAbilityEffect {
        ability: Box<AbilityDef>,
        filter: Filter,
    },
    /// the permanents of the filter (as it resolves) lose the ability until end of turn (Shadowspear)
    LoseAbilityAllEffect {
        ability: Box<AbilityDef>,
        duration: Duration,
        filter: Filter,
    },
    /// a static effect that applies only while the condition holds ("my_turn")
    ConditionalContinuousEffect {
        effect: Box<EffectDef>,
        condition: Condition,
    },
    /// `effect` on each of the ability's targets in turn (`EachTargetPointer`: Dragonspark Reactor's damage to the
    /// player, then to the creature)
    EachTargetEffect {
        effect: Box<EffectDef>,
    },
    /// `effect` on the ability's target number `target` (0 the first; `SecondTargetPointer` is 1)
    TargetPointerEffect {
        target: usize,
        effect: Box<EffectDef>,
    },
    /// the source's base power and toughness are each a count (layer 7a; "creatures_you_control")
    SetBasePowerToughnessSourceEffect {
        count: String,
    },
    /// the source's base power and toughness are each `amount` (layer 7a; Pack Rat, Territorial Kavu)
    SetBasePowerToughnessAmountSourceEffect {
        amount: Amount,
    },
    /// if the target would die this turn, it's exiled instead
    ExileTargetIfDiesEffect,
    /// adds a subtype to the source: as a static ability while it holds, resolving until end of turn
    /// (`Game::added_subtypes`; subtypes aren't in the fingerprint)
    AddCardSubTypeSourceEffect {
        #[serde(default)]
        subtype: String,
    },
    /// as it enters, its controller may pay `life`; if they don't, it enters tapped
    TapSourceUnlessPaysEffect {
        life: i32,
    },
    /// as it enters, its controller may behold a `subtype`; if they don't, it enters tapped
    TapSourceUnlessBeholdEffect {
        subtype: String,
    },
    /// as it enters, its controller may reveal a card of the filter from their hand (`message`, the filter's text);
    /// if they don't, it enters tapped (the snarls and check lands' `RevealTargetFromHandCost`)
    TapSourceUnlessRevealsEffect {
        #[serde(default)]
        filter: Filter,
        message: String,
    },
    /// the first target deals damage equal to its power (times `multiplier`) to the second (Bite Down; Animist's
    /// Might deals twice that)
    DamageWithPowerFromOneToAnotherTargetEffect {
        #[serde(default = "one_i32")]
        multiplier: i32,
    },
    /// each opponent loses `amount` life
    LoseLifeOpponentsEffect {
        amount: Amount,
    },
    /// each opponent loses `amount` life, then you gain life equal to the total lost (`Chancellor of the Dross`)
    DrainOpponentsEffect {
        amount: i32,
    },
    /// your life total becomes `amount` (`SetPlayerLifeSourceEffect`)
    SetControllerLifeEffect {
        amount: i32,
    },
    /// the controller loses `amount` life
    LoseLifeSourceControllerEffect {
        amount: Amount,
    },
    /// the target players lose `amount` life
    LoseLifeTargetEffect {
        amount: Amount,
    },
    /// destroys every permanent of `filter`
    DestroyAllEffect {
        filter: Filter,
    },
    /// deals `amount` damage to each permanent of `filter` the target player (or the target planeswalker's
    /// controller) controls
    DamageAllControlledTargetEffect {
        amount: Amount,
        filter: Filter,
    },
    /// put every card of `filter` in your graveyard onto the battlefield
    ReturnFromYourGraveyardToBattlefieldAllEffect {
        filter: Filter,
    },
    /// deals `amount` damage to every permanent of `filter`
    DamageAllEffect {
        amount: Amount,
        filter: Filter,
    },
    /// the permanents of `filter` get +power/+toughness (static: while on the battlefield; resolving: those there now)
    BoostAllEffect {
        power: Amount,
        toughness: Amount,
        duration: Duration,
        filter: Filter,
        exclude_source: bool,
    },
    /// puts counters on every permanent of `filter`
    AddCountersAllEffect {
        counter: CounterDef,
        filter: Filter,
        /// how many, if not the counter's own number
        #[serde(default)]
        amount: Option<Amount>,
    },
    /// the first target creature fights the second (each deals damage equal to its power to the other)
    FightTargetsEffect,
    /// The creature this Aura enchants (or enchanted as it left) fights the target.
    FightEnchantedTargetEffect,
    /// Mockingbird's enter-as-a-copy (done as it enters)
    MockingbirdEffect,
    /// "you may have this enter as a copy of a permanent of the filter" (`CopyPermanentEffect` in an optional
    /// `EntersBattlefieldAbility`, done as it enters), with the subtypes its applier adds
    CopyPermanentEffect {
        filter: Filter,
        #[serde(default)]
        subtypes: Vec<String>,
        /// what its `CopyApplier` changes in the copy (`CopyApplierDef`)
        #[serde(default)]
        applier: Option<Box<CopyApplierDef>>,
        /// optional duration (`Duration::EndOfTurn` for Cursed Mirror)
        #[serde(default)]
        duration: Option<Duration>,
    },
    /// until your next turn, creatures attacking your opponents get +2/+2 and trample
    GarrukCurseBreakerEffect,
    /// Static: the enchanted creature can't be blocked by more than one creature.
    CantBeBlockedByMoreThanOneAttachedEffect,
    /// destroy the target and every other permanent with its name
    DestroyAllNamedPermanentsEffect,
    /// double the source's counters of a kind
    DoubleCountersSourceEffect {
        name: String,
    },
    /// a static ability's effect in layer 7a: the source's base power is `amount`, its toughness that plus 1
    SetBasePowerToughnessPlusOneSourceEffect {
        amount: Amount,
    },
    /// each opponent loses `amount` life; you gain the life lost this way
    LoseLifeOpponentsYouGainLifeLostEffect {
        amount: Amount,
    },
    /// destroy the target creature if its mana value is `n` or less (`revolt_n` or less with revolt: Fatal Push)
    DestroyTargetIfManaValueEffect {
        n: i32,
        revolt_n: i32,
    },
    /// a static ability's effect: spells of the filter (cast by `who`, relative to its controller) cost {amount} more
    SpellsCostIncreasingAllEffect {
        amount: i32,
        filter: Filter,
        who: String,
        /// only while this holds (`ConditionalCostModificationEffect`: Paladin Class, during your turn)
        #[serde(default)]
        condition: Option<Condition>,
        /// colored mana increase (`SpellsCostIncreasingAllEffect(new ManaCostsImpl<>("{W}"), ...)`)
        #[serde(default)]
        mana: Option<String>,
    },
    /// a static ability's effect (`DAMAGE_PLAYER`/`DAMAGE_PERMANENT` replacements: City on Fire, Tomik, Charging
    /// Tuskodon): damage from a source of `source` (as seen by its controller; `this_source`: this permanent,
    /// `attached_source`: the creature it's attached to) is `times` that much, plus `plus`; `combat`: only combat (or
    /// only noncombat) damage; `to_opponent`: only to an opponent or a permanent of theirs; `players_only`: only to a
    /// player
    ModifyDamageEffect {
        #[serde(default)]
        source: Filter,
        #[serde(default)]
        this_source: bool,
        #[serde(default)]
        attached_source: bool,
        #[serde(default)]
        combat: Option<bool>,
        #[serde(default)]
        to_opponent: bool,
        #[serde(default)]
        players_only: bool,
        #[serde(default = "one_i32")]
        times: i32,
        #[serde(default)]
        plus: i32,
        /// plus the number of these counters on the source of the effect (Fated Firepower's fire counters)
        #[serde(default)]
        plus_counters: Option<String>,
        #[serde(default)]
        condition: Option<Condition>,
    },
    /// a static ability's effect (`ENTERS_THE_BATTLEFIELD` replacements): each permanent of `filter` enters with
    /// `counter` on it (Metallic Mimic), or with riot (`riot`: Rhythm of the Wild's "+1/+1 counter or haste")
    EntersWithCountersAllEffect {
        filter: Filter,
        #[serde(default)]
        counter: Option<CounterDef>,
        #[serde(default)]
        riot: bool,
        /// `counter`'s amount is the number of lands that entered under its controller's control this turn
        /// (Bioengineered Future)
        #[serde(default)]
        per_land_entered: bool,
    },
    /// a static ability's effect (`ADD_COUNTERS` replacements: Hardened Scales, Corpsejack Menace, Doubling Season):
    /// counters put on a permanent of `filter` (of the kind `counter`, if given) are `times` that many, plus `plus`;
    /// `by_you`: only counters its controller puts; `effects_only`: only counters an effect puts (not a cost)
    ModifyCountersAddedEffect {
        filter: Filter,
        #[serde(default)]
        counter: Option<String>,
        #[serde(default = "one_i32")]
        times: i32,
        #[serde(default)]
        plus: i32,
        #[serde(default)]
        by_you: bool,
        #[serde(default)]
        effects_only: bool,
    },
    /// a static ability's effect (`NUMBER_OF_TRIGGERS` replacements: Panharmonicon, Teysa Karlov): a triggered
    /// ability its controller controls triggers an additional time when its source matches `source`, a permanent
    /// whose entering caused it matches `entered`, or one whose dying caused it matches `died` (each one given, and
    /// `condition` if given, must hold; `on_battlefield`: its source is on the battlefield now)
    AdditionalTriggersEffect {
        #[serde(default)]
        source: Option<Filter>,
        #[serde(default)]
        entered: Option<Filter>,
        #[serde(default)]
        died: Option<Filter>,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        on_battlefield: bool,
    },
    /// spells of the filter you cast cost {amount} less (while the condition holds)
    SpellsCostReductionControllerEffect {
        filter: Filter,
        amount: i32,
        #[serde(default)]
        condition: Option<Condition>,
        /// a `DynamicValue` amount instead (Samut's "{X} less, where X is your speed")
        #[serde(default)]
        dynamic: Option<Value>,
        /// "cost {B}{R} less" (`ManaCosts`: Ragemonger), taken off as `SpellCostReductionSourceEffect`'s `mana` is
        #[serde(default)]
        mana: Option<String>,
        /// `upTo` sliding scale choice for generic mana reduction
        #[serde(default)]
        up_to: bool,
        /// when set (e.g. `Duration::EndOfTurn`), resolved as a one-shot effect adding an EOT reduction
        #[serde(default)]
        duration: Option<Duration>,
    },
    /// a static ability's effect: this spell costs {amount} less (if the condition holds; `stack_only`: only while
    /// it's being cast, not for the playable check)
    SpellCostReductionSourceEffect {
        amount: i32,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        stack_only: bool,
        /// "this spell costs {2}{U} less" (`SpellCostReductionSourceEffect(ManaCosts, condition)`): each colored
        /// symbol takes one of that color off its cost, a reduction left over is lost, and the generic part takes
        /// generic off (`CardUtil.adjustCost(…, false)`); `amount` is then 0
        #[serde(default)]
        mana: Option<String>,
    },
    /// a static ability's effect: this spell costs {amount} more (if the condition holds; `stack_only`: only while
    /// it's being cast, not for the playable check: Dragon's Prey "if it targets a Dragon")
    SpellCostIncreaseSourceEffect {
        amount: i32,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        stack_only: bool,
    },
    /// you lose life equal to the target's mana value, then destroy it (Feed the Swarm)
    FeedTheSwarmEffect,
    /// 4 damage to the target; if a nonred permanent was dealt damage, you sacrifice a land (Redcap Melee)
    RedcapMeleeEffect,
    /// the first target deals damage equal to its power to the second; with trample, the excess to its controller
    RamThroughEffect,
    /// destroy each nonland permanent with mana value 2 or less; add {B} or {G} for each (Culling Ritual)
    CullingRitualEffect,
    /// 2 damage to any target; if a player was dealt damage, scry 1 (Play with Fire)
    PlayWithFireEffect,
    /// choose odd or even; exile each creature whose mana value is (Extinction Event)
    ExtinctionEventEffect,
    /// destroy all creatures; gain 1 life for each destroyed (Fumigate)
    FumigateEffect,
    /// this connives: its controller draws a card, then discards one; a nonland card discarded puts a +1/+1 counter
    /// on it
    ConniveSourceEffect,
    /// tribute N: as this enters, an opponent of your choice may put N +1/+1 counters on it (`TributeEffect`)
    TributeEffect {
        amount: i32,
    },
    /// exploit: you may sacrifice a creature (`ExploitEffect`), then "when this exploits a creature" triggers
    ExploitEffect,
    /// deals damage to the target player equal to the noncreature spells they cast this turn
    MagebaneLizardEffect,
    /// you may cast spells of the filter as though they had flash
    CastAsThoughItHadFlashAllEffect {
        filter: Filter,
        #[serde(default)]
        any_player: bool,
    },
    /// until your next turn, you may cast spells of the filter as though they had flash (Teferi, Time Raveler's +1)
    CastAsThoughItHadFlashUntilYourNextTurnEffect {
        filter: Filter,
    },
    /// a static as-though effect (`CastAsThoughItHadFlash…Effect`) while a condition holds
    ConditionalAsThoughEffect {
        effect: Box<EffectDef>,
        condition: Condition,
    },
    /// a card's own "you may cast this spell as though it had flash" (from any zone; inside a conditional one)
    CastAsThoughItHadFlashSourceEffect,
    /// enchanted permanent can't attack or block, and its activated abilities (mana abilities too) can't be activated
    CantBlockAttackActivateAttachedEffect,
    /// this can't be blocked by more than one creature (`setMaxBlockedBy(1)`)
    CantBeBlockedByMoreThanOneSourceEffect,
    /// this can't block creatures of the filter
    CantBlockCreaturesSourceEffect {
        filter: Filter,
    },
    /// `{this} can't attack if defending player controls <filter>` (`CantAttackIfDefenderControlsPermanent`)
    CantAttackIfDefenderControlsPermanent {
        filter: Filter,
    },
    /// creatures of the filter can't block: a static, or until end of turn as it resolves. Either way the filter is
    /// looked at each time (Java's `RestrictionEffect` locks nothing in)
    CantBlockAllEffect {
        filter: Filter,
        duration: Duration,
    },
    /// `CantAttackBlockAllEffect`: creatures of the filter can't attack or block
    CantAttackBlockAllEffect {
        filter: Filter,
        duration: Duration,
    },
    /// creatures of the filter can't be blocked, as `CantBlockAllEffect`
    CantBeBlockedAllEffect {
        filter: Filter,
        duration: Duration,
    },
    /// puts the source's counters (as it last existed, when it's gone) on the target: each kind, or only `counter`
    PutSourceCountersOnTargetEffect {
        #[serde(default)]
        counter: Option<String>,
    },
    /// a static ability's effect: untap the source during each other player's untap step
    UntapSourceDuringEachOtherPlayersUntapStepEffect,
    /// an emblem's static: its controller draws a card during each opponent's draw step (`setDrawsOnOpponentsTurn`,
    /// Teferi, Who Slows the Sunset's `TeferiWhoSlowsTheSunsetEmblemEffect`)
    DrawsOnOpponentsTurnEffect,
    /// a static ability's effect: untap the permanents of `filter` during each other player's untap step
    UntapAllDuringEachOtherPlayersUntapStepEffect {
        filter: Filter,
    },
    /// doubles the counters of the kind on each permanent of `filter`
    DoubleCounterOnEachPermanentEffect {
        name: String,
        filter: Filter,
    },
    /// doubles the counters of the kind on each target permanent
    DoubleCountersTargetEffect {
        name: String,
    },
    /// "if this is the `n`th time this ability has resolved this turn" (or `n`th or later), its effects
    IfAbilityHasResolvedXTimesEffect {
        n: u32,
        #[serde(default)]
        or_more: bool,
        effects: Vec<EffectDef>,
    },
    /// the creature the source is attached to gets +power/+toughness until end of turn (Adventuring Gear)
    BoostEquippedUntilEndOfTurnEffect {
        power: Amount,
        toughness: Amount,
    },
    /// the creature the source is attached to gains the ability until end of turn (`GainAbilityAttachedEffect`
    /// with `Duration.EndOfTurn`: Aspect of Manticore's first strike)
    GainAbilityAttachedUntilEndOfTurnEffect {
        ability: Box<AbilityDef>,
    },
    /// the target permanents lose the ability until end of turn, or until your next turn
    LoseAbilityTargetEffect {
        ability: Box<AbilityDef>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        until_your_next_turn: bool,
    },
    /// the source loses the ability until end of turn
    LoseAbilitySourceEffect {
        ability: Box<AbilityDef>,
        #[serde(default)]
        duration: Option<Duration>,
    },
    /// a static: the creature the source is attached to loses the ability
    LoseAbilityAttachedEffect {
        ability: Box<AbilityDef>,
    },
    /// the target creatures gain protection from the color of your choice until end of turn
    GainProtectionFromColorTargetEffect,
    /// the target permanents become the card types besides their others (until end of turn, or for good)
    AddCardTypeTargetEffect {
        types: Vec<CardType>,
        duration: Duration,
    },
    /// a static: the creature the source is attached to has the subtype besides its others
    AddCardSubtypeAttachedEffect {
        subtype: String,
    },
    /// target player gains `amount` life
    GainLifeTargetEffect {
        amount: Amount,
    },
    /// each player loses `amount` life, from the controller on in turn order
    LoseLifeAllPlayersEffect {
        amount: Amount,
    },
    /// the player the source is attacking loses `amount` life
    LoseLifeDefendingPlayerEffect {
        amount: Amount,
    },
    /// a static: your opponents can't gain life
    CantGainLifeOpponentsEffect,
    /// removes up to `counter.amount` counters of its kind from the source
    RemoveCounterSourceEffect {
        counter: CounterDef,
    },
    /// a static: creatures of the filter can't be blocked by more than one creature
    CantBeBlockedByMoreThanOneAllEffect {
        filter: Filter,
    },
    /// prevent all damage permanents of the filter (any source, with no filter) would deal this turn (Fog)
    PreventAllDamageByAllPermanentsEffect {
        #[serde(default)]
        filter: Option<Filter>,
        #[serde(default)]
        combat_only: bool,
    },
    /// prevent all damage that would be dealt to permanents of the filter (and to you, with `and_to_you`): a static,
    /// or until end of turn as it resolves
    PreventAllDamageToAllEffect {
        filter: Filter,
        duration: Duration,
        #[serde(default)]
        combat_only: bool,
        #[serde(default)]
        noncombat_only: bool,
        #[serde(default)]
        and_to_you: bool,
    },
    /// prevent all combat damage that would be dealt to the source, or by it with `by` (a static, or this turn)
    PreventCombatDamageToSourceEffect {
        duration: Duration,
        #[serde(default)]
        by: bool,
    },
    /// prevent the next `amount` damage (all of it, with none) that would be dealt to the targets this turn
    PreventDamageToTargetEffect {
        #[serde(default)]
        amount: Option<i32>,
        #[serde(default)]
        dynamic_amount: Option<Amount>,
        #[serde(default)]
        combat_only: bool,
    },
    /// `PreventDamageByColorEffect`: if a source of `color` would deal damage to you, prevent `amount` of it
    PreventDamageByColorEffect {
        color: Color,
        amount: i32,
    },
    /// `PreventNextDamageFromChosenSourceToTargetEffect`: choose a source; prevent the next damage it deals to target
    PreventNextDamageFromChosenSourceToTargetEffect {
        #[serde(default)]
        filter: Option<Filter>,
        #[serde(default)]
        only_combat: bool,
    },
    /// layer 7b until end of turn: the target creatures have base power and toughness N/N
    SetBasePowerToughnessTargetEffect {
        power: Amount,
        toughness: Amount,
        /// for good (`Duration.EndOfGame`), not until end of turn
        #[serde(default)]
        permanent: bool,
    },
    /// layer 7b: the source has base power and toughness N/N, as a static (`WhileOnBattlefield`, usually in a
    /// conditional one) or until end of turn as it resolves
    SetBasePowerToughness7bSourceEffect {
        power: i32,
        toughness: i32,
        duration: Duration,
    },
    /// layer 7b: the enchanted or equipped creature has base power and toughness N/N
    SetBasePowerToughnessAttachedEffect {
        power: i32,
        toughness: i32,
    },
    /// layer 7b: the permanents of the filter, as a static; or the ones there as it resolves, until end of turn
    SetBasePowerToughnessAllEffect {
        power: Amount,
        toughness: Amount,
        duration: Duration,
        filter: Filter,
    },
    /// each opponent can cast spells only any time they could cast a sorcery (Teferi, Time Raveler)
    TeferiTimeRavelerEffect,
    /// return the target legendary creature card from your graveyard to the battlefield; it gains haste; exile it at
    /// the beginning of the next end step (Goryo's Vengeance)
    GoryosVengeanceEffect,
    /// reveal the top ten cards; for each card type, you may put a card of that type into your hand; the rest go on
    /// the bottom in a random order (Atraxa, Grand Unifier)
    AtraxaGrandUnifierEffect,
    /// exile the top `amount` cards (choosing one of them with `choose_one`); you may play them until the end of
    /// this turn (`EndOfTurn`) or of your next one (`UntilEndOfYourNextTurn`)
    ExileTopXMayPlayUntilEffect {
        amount: Amount,
        #[serde(default)]
        choose_one: bool,
        duration: String,
    },
    /// each opponent can't draw more than one card each turn
    NarsetParterOfVeilsEffect,
    /// you may play `amount` additional lands on each of your turns; with `all`, each player on each of their turns
    /// (`PlayAdditionalLandsAllEffect`: Ghirapur Orrery)
    PlayAdditionalLandsControllerEffect {
        amount: u32,
        #[serde(default)]
        all: bool,
    },
    /// the resolving spell's card goes to the top (or bottom) of its owner's library (Sanguine Sacrament)
    ReturnToLibrarySpellEffect {
        top: bool,
    },
    /// you may play `amount` additional lands this turn (resolving: Plant Beans)
    PlayAdditionalLandsThisTurnEffect {
        amount: u32,
    },
    /// you may play lands from your graveyard
    PlayLandsFromGraveyardControllerEffect,
    /// `PlayFromGraveyardControllerEffect(filter[, duration])`: you may play the cards of the filter from your graveyard
    /// (lands played, spells cast; not a nonland card without a mana cost), as a static ability (while its source is on
    /// the battlefield) or resolving until end of turn (`duration` "EndOfTurn")
    PlayFromGraveyardControllerEffect {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        duration: Option<String>,
    },
    /// `PlayFromTopOfLibraryEffect`: you may play lands and cast spells of the filter from the top of your library
    /// (checked against the face being played)
    PlayFromTopOfLibraryEffect {
        #[serde(default)]
        filter: Filter,
        /// Bolas's Citadel: a spell cast this way costs life equal to its mana value rather than its mana cost
        #[serde(default)]
        pay_life: bool,
        /// Mikey & Don, Party Planners: a creature spell cast this way enters with an additional +1/+1 counter
        #[serde(default)]
        plus_one_counter: bool,
    },
    /// `CastFromHandWithoutPayingManaCostEffect`: you may cast spells of the filter (from your hand with
    /// `from_hand`) without paying their mana costs (Omniscience): an alternative cost of yours
    CastFromHandWithoutPayingManaCostEffect {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        from_hand: bool,
    },
    /// `WUBRGInsteadEffect`: you may pay {W}{U}{B}{R}{G} rather than pay the mana cost for spells you cast
    WubrgInsteadEffect,
    /// `CantPayLifeOrSacrificeAbility`: players can't pay life (or sacrifice permanents of `sacrifice_filter`) to cast spells or activate abilities
    CantPayLifeOrSacrificeEffect {
        #[serde(default)]
        non_mana_only: bool,
        #[serde(default)]
        sacrifice_filter: Option<Filter>,
    },
    /// `TargetsHaveToTargetPermanentIfAbleEffect`: opponents must target a Flagbearer if able
    TargetsHaveToTargetPermanentIfAbleEffect,
    /// `CastFromGraveyardOnceDuringEachOfYourTurnAbility` with an additional cost (Exploration Broodship,
    /// Kotis, Sibsig Champion)
    CastFromGraveyardOnceWithCostEffect {
        filter: Filter,
        cost: Vec<CostDef>,
    },
    /// `CastFromGraveyardOnceDuringEachOfYourTurnAbility`'s effect: once during each of your turns, you may cast a
    /// spell of the filter from your graveyard
    CastFromGraveyardOnceEffect {
        #[serde(default)]
        filter: Filter,
    },
    /// `LookAtTopCardOfLibraryAnyTimeEffect`: you may look at the top card of your library any time (views only)
    LookAtTopCardOfLibraryAnyTimeEffect,
    /// "creatures of the filter can't attack you (or planeswalkers you control) unless their controller pays `cost`
    /// for each" (`CantAttackYouUnlessPayAllEffect` in a static ability; a `ConditionalReplacementEffect` around it
    /// gives the condition): each attacker's cost is asked as it's declared. `generic`, when set, replaces `cost`
    /// with {N} for that number (`getManaCostToPay` overridden), and no cost at all when it's 0
    CantAttackYouUnlessPayAllEffect {
        #[serde(default)]
        cost: String,
        #[serde(default)]
        generic: Option<Amount>,
        #[serde(default)]
        planeswalkers: bool,
        #[serde(default)]
        only_planeswalkers: bool,
        #[serde(default)]
        life: i32,
        #[serde(default)]
        until_your_next_turn: bool,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        condition: Option<Condition>,
    },
    /// "you lose half your life, rounded up" (`LoseHalfLifeEffect`)
    LoseHalfLifeEffect,
    /// "creatures can't block unless their controller pays `cost` for each blocking creature they control"
    /// (`CantBlockUnlessPayManaAllEffect` in a static ability; `condition`: while it holds, Archangel of Tithes' "as
    /// long as it's attacking"): each blocker's cost is asked as it's declared
    CantBlockUnlessPayManaAllEffect {
        cost: String,
        #[serde(default)]
        condition: Option<Condition>,
    },
    /// `LookAtOpponentFaceDownCreaturesAnyTimeEffect`: you may look at face-down creatures you don't control any
    /// time (views only)
    LookAtOpponentFaceDownCreaturesAnyTimeEffect,
    /// `PlayWithTheTopCardRevealedEffect`: you (`all`: every player) play with the top card of the library revealed
    /// (views only)
    PlayWithTheTopCardRevealedEffect {
        #[serde(default)]
        all: bool,
    },
    /// exiles the target card from a graveyard; if it was a creature card, `then` (a Clue)
    RavenEagleEffect {
        then: Box<EffectDef>,
    },
    /// "when that creature dies this turn, …" (`WhenTargetDiesDelayedTriggeredAbility`): armed on the first target
    /// as it is now; `to_player`: its effects' target is that creature's controller as it died
    CreateWhenTargetDiesDelayedEffect {
        effects: Vec<EffectDef>,
        rule: String,
        #[serde(default)]
        to_player: bool,
        /// "when that creature dies under your control this turn" (`onlyControlled`: it doesn't trigger when it dies
        /// under another player's control)
        #[serde(default)]
        only_controlled: bool,
        /// `SetTargetPointer.CARD`: target pointer points at the card in the graveyard
        #[serde(default)]
        to_card: bool,
        /// `SetTargetPointer.PERMANENT`: target pointer points at the permanent's LKI
        #[serde(default)]
        to_permanent: bool,
        /// `SaffiEriksdotter`: only when the creature is put into its owner's graveyard who is this ability's controller
        #[serde(default)]
        only_owned: bool,
        /// `FightForTheThrone`: which target group index to watch (default 0)
        #[serde(default)]
        target_index: usize,
        /// intervening-if condition on the delayed trigger (`FightForTheThrone`)
        #[serde(default)]
        condition: Option<Condition>,
        /// `XiraTheGoldenSting`: lasts past end of turn (until watched object leaves battlefield)
        #[serde(default)]
        permanent_duration: bool,
        /// `XiraTheGoldenSting`: watched creature must have at least one counter of this type when it dies
        #[serde(default)]
        require_counter: Option<String>,
    },
    /// `CreateDelayedTriggeredAbilityEffect` (or a handler's `game.addDelayedTriggeredAbility`) of a card's own
    /// `DelayedTriggeredAbility` class with an event trigger: `ability` is it as a triggered ability (a trigger
    /// handler's base and check); it waits in `Game::delayed_triggers`, pointing at what this ability points at,
    /// until the cleanup step (`end_of_turn`, `Duration.EndOfTurn`) or for the game, and once it has triggered it's
    /// gone if `once` (`triggerOnlyOnce`); `no_copy_targets`: it points at nothing (`copyTargets` false)
    CreateDelayedTriggerEffect {
        ability: Box<AbilityDef>,
        #[serde(default)]
        end_of_turn: bool,
        #[serde(default)]
        until_end_of_next_turn: bool,
        #[serde(default)]
        until_your_next_turn: bool,
        #[serde(default)]
        once: bool,
        #[serde(default)]
        no_copy_targets: bool,
    },
    /// "target land gains \"{T}: Add ...\" until {this} is cast from exile. You may cast {this} for as long as it
    /// remains exiled." (`GiveManaAbilityAndCastSourceAbility`)
    GiveManaAbilityAndCastSourceEffect {
        colors: String,
    },
    /// "at the beginning of the next end step, …" (`CreateDelayedTriggeredAbilityEffect` with
    /// `AtTheBeginOfNextEndStepDelayedTriggeredAbility`)
    CreateNextEndStepDelayedEffect {
        effects: Vec<EffectDef>,
        rule: String,
        /// its effects act on the creating ability's targets as they are now (`CreateDelayedTriggeredAbilityEffect`'s
        /// copied target pointer: In Thrall to the Pit's "sacrifice that creature")
        #[serde(default)]
        fixed_targets: bool,
        /// `TargetController.YOU`: triggers at the beginning of its controller's next end step
        #[serde(default)]
        your_next_end_step: bool,
    },
    /// "… at the beginning of the next turn's upkeep" (`AtTheBeginOfNextUpkeepDelayedTriggeredAbility`)
    CreateNextUpkeepDelayedEffect {
        effects: Vec<EffectDef>,
        rule: String,
    },
    /// "at the beginning of the next combat, …" (`AtTheBeginOfCombatDelayedTriggeredAbility`: Legion's Initiative)
    CreateNextCombatDelayedEffect {
        effects: Vec<EffectDef>,
        rule: String,
    },
    /// same, copying the creating ability's targets (Sapphire Charm)
    CreateNextUpkeepDelayedWithTargetsEffect {
        effects: Vec<EffectDef>,
        rule: String,
    },
    /// "at the beginning of your next upkeep, …" (`AtTheBeginOfYourNextUpkeepDelayedTriggeredAbility`): the
    /// controller's next upkeep
    CreateYourNextUpkeepDelayedEffect {
        effects: Vec<EffectDef>,
        rule: String,
        #[serde(default)]
        copy_targets: bool,
    },
    /// "… at the beginning of your next main phase" (`AtTheBeginOfMainPhaseDelayedTriggeredAbility` with
    /// `TargetController.YOU`): `phase` "main", "main_this_turn", "precombat" or "postcombat"
    CreateNextMainPhaseDelayedEffect {
        effects: Vec<EffectDef>,
        rule: String,
        phase: String,
    },
    /// Expressive Iteration: of the top three cards, one into your hand, one on the bottom, one exiled (you may play
    /// it this turn)
    ExpressiveIterationEffect,
    /// look at the top card of target player's library (only its controller sees it)
    LookLibraryTopCardTargetPlayerEffect,
    /// look at the top `amount` cards of target player's library; optionally have that player shuffle (`Visions`)
    LookLibraryTopCardsTargetPlayerEffect {
        amount: usize,
        #[serde(default)]
        may_shuffle: bool,
    },
    /// wraps an effect on a triggered ability with `setCanFizzle(false)` (Gilded Drake)
    NoFizzleEffect {
        effect: Box<EffectDef>,
    },
    /// "when you next cast a creature spell this turn, that creature enters with `amount` additional +1/+1
    /// counters" (`AddCounterNextSpellDelayedTriggeredAbility`)
    CreateNextCreatureSpellDelayedEffect {
        amount: i32,
        rule: String,
        #[serde(default)]
        filter: Filter,
    },
    /// the target spell enters with `amount` additional +1/+1 counters
    AddCounterNextSpellEffect {
        amount: i32,
    },
    /// untap up to `amount` tapped lands (`only_controlled`: lands you control, `UntapLandsEffect(n, true, true)`)
    UntapLandsEffect {
        amount: usize,
        #[serde(default)]
        only_controlled: bool,
    },
    /// puts the target permanent into its owner's library `n`th from the top
    PutIntoLibraryNFromTopTargetEffect {
        n: usize,
    },
    /// a static ability's effect: if one or more creature tokens would be created under your control, that many of
    /// `token` are created instead (Divine Visitation); `artifacts`: artifact tokens instead (Draconic Visitor)
    ReplaceCreatureTokensEffect {
        token: TokenDef,
        #[serde(default)]
        artifacts: bool,
    },
    /// if one or more tokens would be created under your control, twice (`times`) that many are created instead
    /// (`creatures_only`: creature tokens, Ojer Taq)
    CreateTwiceThatManyTokensEffect {
        #[serde(default = "two_i32")]
        times: i32,
        #[serde(default)]
        creatures_only: bool,
    },
    /// deals X (the damage this was dealt) to the target; a player dealt damage this way can't gain life for the
    /// rest of the game
    ScreamingNemesisEffect,
    /// exiles the target cards from graveyards; for each creature card, you gain 1 life and each opponent loses 1
    /// (Graveyard Trespasser and its back face)
    GraveyardTrespasserEffect,
    /// transforms the source, if it's still that permanent
    TransformSourceEffect,
    /// the target gets +X/+0 until end of turn, X its power (Mightform Harmonizer: "double the power")
    MightformHarmonizerEffect,
    /// each creature card exiled with the source enters under your control with a flying counter, a 1/1 Spirit in
    /// addition to its other types
    GhostVacuumEffect,
    /// a token copy of the target, with haste, sacrificed at the beginning of the next end step
    ReflectionOfKikiJikiEffect,
    /// with one or fewer cards in your hand, each card you'd draw is two instead
    QuantumRiddlerReplacementEffect,
    /// noncombat damage from a source you control to an opponent or their permanent is 2 more (Artist's Talent)
    ArtistsTalentEffect {
        #[serde(default)]
        condition: Option<Condition>,
    },
    /// static: cards in your graveyard matching `filter` have unearth `cost` (`Dregscape Sliver`, `Mishra, Tamer of
    /// Mak Fawa`, `Sedris, the Traitor King`, `Solemn Doomguide`)
    GrantUnearthInGraveyardEffect {
        filter: Filter,
        cost: String,
    },
    /// static: cards in your hand (or each player's hand when `all_players`) matching `filter` have cycling (or
    /// typecycling searching `search_filter`) `cost` (`Tectonic Reformation`, `Homing Sliver`, `Jo Grant`,
    /// `Rhet-Tomb Mystic`)
    GrantCyclingInHandEffect {
        filter: Filter,
        cost: String,
        #[serde(default)]
        search_filter: Option<Filter>,
        #[serde(default)]
        all_players: bool,
        #[serde(default)]
        label: String,
    },
    /// static: cards you own matching `filter` have madness equal to their mana cost (`Falkenrath Gorger`)
    GrantMadnessInHandEffect {
        filter: Filter,
    },
    /// static: the first spell you cast each turn (or from exile when `from_exile`) has `ability` (`Maelstrom Nexus`,
    /// `Wild-Magic Sorcerer`)
    GainAbilityFirstSpellEffect {
        ability: Box<AbilityDef>,
        #[serde(default)]
        from_exile: bool,
    },
    /// one-shot: spells you cast matching `filter` this turn gain `ability` (`Yidris, Maelstrom Wielder`)
    GainAbilityTurnSpellsEffect {
        ability: Box<AbilityDef>,
        #[serde(default)]
        filter: Filter,
    },
    /// static in hand (`Zone.HAND`): discarded by an opponent's spell or ability, enters with `counter` (`Dodecapod`)
    DiscardOntoBattlefieldWithCountersEffect {
        counter: CounterDef,
    },
    /// static on stack (`Zone.STACK`): spells targeting this spell on the stack cost `{amount}` more (`Kaervek's Torch`)
    StackSpellTargetTaxEffect {
        amount: u32,
    },
    /// static: your commander costs `{1}` less to cast for each time it's been cast from the command zone (`Myth Unbound`)
    CommanderCostReductionPerCastEffect,
    /// static: cards in graveyards lose all abilities (`Yixlid Jailer`)
    GraveyardCardsLoseAllAbilitiesEffect,
    /// static: a card in your graveyard gains `ability` while in your graveyard (`Viral Spawning` flashback)
    GraveyardGainFlashbackSourceEffect {
        cost: String,
    },
    /// `OathOfLiegesEffect`: active player may search their library for a basic land card and put it onto the
    /// battlefield, then shuffle
    OathOfLiegesEffect,
    /// `OathOfMagesEffect`: active player may have source deal 1 damage to target player
    OathOfMagesEffect,
    /// `LeyLineEffect`: active player may put a +1/+1 counter on target creature
    LeyLineEffect,
    /// `OpenTheWayEffect`: reveal cards from top of library until X lands, put them onto BF tapped, rest bottom random
    OpenTheWayEffect,
    /// `VincentsLimitBreakEffect`: until EOT, target creature gains "when this creature dies, return it to the
    /// battlefield tapped under its owner's control" and has base P/T `power/toughness`
    VincentsLimitBreakEffect {
        power: i32,
        toughness: i32,
    },
    /// `ReleaseSacrificeEffect`: each player sacrifices an artifact, a creature, an enchantment, a land, and a
    /// planeswalker
    ReleaseSacrificeEffect,
    /// `PrimalPlasmaReplacementEffect`: as it enters, choose 3/3, 2/2 with flying, or 1/6 with defender
    PrimalPlasmaReplacementEffect {
        #[serde(default)]
        artifact: bool,
    },
    /// become a copy of a target (or sacrificed) permanent, keeping the resolving ability (and optionally `keep_name` /
    /// `extra_ability`; when `if_monarch_token` and controller is monarch, create a token copy instead)
    BecomeCopyKeepAbilityEffect {
        #[serde(default)]
        optional: bool,
        #[serde(default)]
        from_sacrificed: bool,
        #[serde(default)]
        if_monarch_token: bool,
        #[serde(default)]
        keep_name: Option<String>,
        #[serde(default)]
        extra_ability: Option<Box<AbilityDef>>,
    },
    /// `CreateDelayedTriggeredAbilityEffect(CastNextSpellDelayedTriggeredAbility(...))`: when you next cast a spell
    /// matching `filter` this turn, run `effects` with that spell as fixed target
    CreateNextSpellDelayedEffect {
        #[serde(default)]
        filter: Option<Filter>,
        effects: Vec<EffectDef>,
        #[serde(default)]
        rule: Option<String>,
    },
    /// `ThunderclapDrakeEffect`: copy target spell on stack once for each time you cast your commander this game
    CopyTargetSpellCommanderCastsEffect,
    /// `BrassInfiniscopeDelayedEffect`: draw 1 card and gain floor(X / 2) life where X is the cast spell's X
    GainLifeHalfSpellXEffect,
    /// `SolarArrayEffect`: target spell on stack gains sunburst
    GrantSpellSunburstEffect,
    /// `FaceVillainousChoiceOpponentsEffect`: each opponent faces a villainous choice (`Dr. Eggman`, `Ensnared by the
    /// Mara`, `Sycorax Commander`, `The Dalek Emperor`)
    FaceVillainousChoiceOpponentsEffect {
        kind: String,
        #[serde(default)]
        token: Option<TokenDef>,
    },
    /// `TecutlanTheSearingRiftEffect`: discover X where X is the cast spell's mana value
    DiscoverCastSpellMvEffect,
    /// `TheMyriadPoolsCopyEffect`: target permanent becomes a copy of the cast spell until end of turn
    CopyCastSpellTargetUntilEotEffect,
    /// become a copy of target permanent (until EOT or until your next turn) with copy-applier modifications
    /// (`Absorbing Man`, `Shore Leave Planet`)
    BecomeCopyModifiedTargetEffect {
        #[serde(default)]
        until_next_turn: bool,
        #[serde(default)]
        keep_name: Option<String>,
        #[serde(default)]
        power: Option<i32>,
        #[serde(default)]
        toughness: Option<i32>,
        #[serde(default)]
        add_types: Vec<CardType>,
        #[serde(default)]
        add_subtypes: Vec<String>,
        #[serde(default)]
        add_supertypes: Vec<String>,
        #[serde(default)]
        remove_legendary: bool,
        #[serde(default)]
        extra_ability: Option<Box<AbilityDef>>,
    },
    /// `WallOfStolenIdentityCopyEffect`: optional enter as copy of any creature (Wall + defender), fire reflexive
    /// trigger to tap copied creature and it doesn't untap while you control this
    WallOfStolenIdentityCopyEffect,
    /// reflexive trigger resolution for `WallOfStolenIdentityCopyEffect`
    TapAndDontUntapWhileControlledTargetEffect,
    /// delayed trigger: when you lose control of target permanent, tap it (`Magus of the Unseen`, `Ray of Command`)
    TapOnLoseControlTargetEffect {
        #[serde(default)]
        rule: String,
    },
    /// `StolenUniformAttachEffect`: attach target 1 (Equipment) to target 0 (creature)
    StolenUniformAttachEffect,
    /// `StolenUniformTriggerEffect`: when you lose control of target 1 this turn, if attached to a creature you
    /// control, unattach it
    UnattachOnLoseControlTargetEffect,
    /// `Glimpse the Impossible` delayed trigger creator (next end step: put remaining exiled cards into GY and create
    /// that many Eldrazi Spawn tokens)
    GlimpseTheImpossibleDelayedEffect {
        token: TokenDef,
    },
    /// `GlimpseTheImpossibleEffect` resolution at next end step
    GlimpseTheImpossibleResolveEffect {
        token: TokenDef,
    },
    /// `Shirei, Shizo's Caretaker` delayed trigger creator (next end step: if source is still on BF, may return died
    /// card from GY to BF)
    ShireiDelayedReturnEffect,
    /// `Shirei, Shizo's Caretaker` delayed trigger resolution
    ShireiResolveReturnEffect,
    /// `HeartWolfDelayedTriggeredAbility`: when target creature leaves BF this turn, sacrifice source
    HeartWolfDelayedSacrificeEffect,
    /// `AlhammarretHighArbiterEffect`: opponents reveal hands, choose name of a revealed nonland card
    AlhammarretHighArbiterEffect,
    /// static: opponents can't cast spells with `source.chosen_name` (`Alhammarret, High Arbiter`)
    OpponentsCantCastChosenNameEffect,
    /// `TalonGatesOfMadaraEffect`: put source from your hand onto the battlefield
    PutSourceFromHandOntoBattlefieldEffect,
    /// `ChooseBlockersEffect`: controller chooses blockers until end of turn (or end of combat)
    ChooseBlockersEffect {
        #[serde(default)]
        end_of_combat: bool,
    },
    /// `MeleeTriggeredAbility`: this combat, whenever a creature attacks and isn't blocked, untap and remove from combat
    MeleeDelayedTriggerEffect,
    /// `PutCardIntoPlayWithHasteAndSacrificeEffect(..., Duration.EndOfTurn)` (`Incandescent Soulstoke`)
    PutCardIntoPlayWithHasteAndSacrificeEffect {
        filter: Filter,
    },
    /// `Ghoulish Impetus`: at the beginning of the next end step, return source from GY to BF under your control
    ReturnSourceAtNextEndStepEffect,
    /// delayed resolution for `ReturnSourceAtNextEndStepEffect`
    ReturnSourceFromGyEffect,
    /// `Thawing Glaciers`: at the beginning of the next cleanup step, return source to owner's hand
    ReturnSourceAtNextCleanupEffect,
    /// `ChooseCardTypeEffect`: choose a card type (excluding `excluded`), stored in `source.chosen_type`
    ChooseCardTypeEffect {
        #[serde(default)]
        excluded: Vec<CardType>,
    },
    /// `OneShotNonTargetEffect(LookAtTargetPlayerHandEffect, TargetOpponent)`: look at an opponent's hand
    LookAtOpponentHandEffect,
    /// static: mana spent to cast this spell must come from sources matching `filter` (`Hogaak`, `Myr Superion`)
    SpellManaSourceFilterEffect {
        filter: Filter,
    },
    /// `FinishVotingTriggeredAbility` payoffs (`Erestor of the Council`, `Grudge Keeper`, `Model of Unity`)
    FinishVotingEffect {
        kind: String,
        #[serde(default)]
        token: Option<TokenDef>,
    },
    /// `ChooseSecretOpponentEffect`: secretly choose an opponent (`Emissary of Grudges`, `Guardian Archon`, `Stalking Leonin`)
    ChooseSecretOpponentEffect,
    /// secret-opponent reveal payoffs (`Emissary of Grudges`, `Guardian Archon`, `Stalking Leonin`)
    SecretOpponentEffect {
        kind: String,
    },
    /// `BronzeBombshellEffect`: controller sacrifices it; if they do, it deals 7 damage to them
    BronzeBombshellEffect,
    /// `TideOfWarEffect`: flip a coin; win -> sac each blocking creature, lose -> sac each blocked creature
    TideOfWarEffect,
    /// `SitaVarmaMaskedRacerMayEffect`: may set base P/T of other creatures you control to source's power until EOT
    SitaVarmaMayEffect,
    /// `RedemptorDreadnoughtEffect`: if a card is exiled with source, +X/+X until EOT where X is total power
    RedemptorDreadnoughtEffect,
    /// delayed cleanup resolution for `DistributeCountersRemoveAtEotEffect` (`Bounty of the Hunt`, `Shambling Swarm`)
    RemoveCountersAtCleanupEffect,
    /// a static: the cards of the filter you own outside the battlefield (any card in exile) and the spells of it you
    /// control have the ability (`GainAbilityControlledSpellsEffect`: convoke, improvise, delve, lifelink, deathtouch)
    GainAbilityControlledSpellsEffect {
        ability: Box<AbilityDef>,
        filter: Filter,
    },
    /// you have the ability (hexproof); resolving with `until_end_of_turn`, until end of turn (Dawn's Truce),
    /// or with `until_your_next_turn`, until your next turn (The One Ring)
    GainAbilityControllerEffect {
        ability: Box<AbilityDef>,
        #[serde(default)]
        until_end_of_turn: bool,
        #[serde(default)]
        until_your_next_turn: bool,
    },
    /// "when you cast your next instant or sorcery spell this turn, copy that spell. You may choose new targets for
    /// the copy." (`CopyNextSpellDelayedTriggeredAbility`; with a filter, the next spell of it, and its rule)
    CreateCopyNextSpellDelayedEffect {
        #[serde(default)]
        filter: Option<Filter>,
        #[serde(default)]
        rule: Option<String>,
        /// the copies made (Sea Gate Stormcaller kicked: twice), one when it's left out
        #[serde(default)]
        copies: Option<u32>,
    },
    /// copy the spell the target pointer points at (`CopyTargetStackObjectEffect`): new targets may be chosen unless
    /// `keep_targets`; `not_legendary` is `RemoveTypeCopyApplier(SuperType.LEGENDARY)`
    CopyTargetSpellEffect {
        #[serde(default)]
        keep_targets: bool,
        #[serde(default)]
        not_legendary: bool,
        /// what it copies may be an activated or triggered ability too (`TargetStackObject`)
        #[serde(default)]
        abilities: bool,
    },
    /// "change the target of" (`force`, one target that must change) or "you may choose new targets for" the target
    /// spell or ability (`ChooseNewTargetsTargetEffect`, `StackObjectImpl.chooseNewTargets`)
    ChooseNewTargetsTargetEffect {
        #[serde(default)]
        force: bool,
    },
    /// exile your top card; you may cast it, and if you don't, 2 damage to each opponent
    ChandraTorchOfDefianceEffect,
    /// exile the target spell (into the source's exile zone)
    SpellQuellerEntersEffect,
    /// the card the source exiled: its owner may cast it without paying its mana cost
    SpellQuellerLeavesEffect,
    /// copy the spell that's this ability's source (casualty's "when you do"); its controller may choose new targets
    CopySourceSpellEffect,
    /// replicate's cast trigger: a copy of the spell for each time its replicate cost was paid
    ReplicateCopyEffect,
    /// `CommanderStormEffect`: copy the spell once per time its controller cast their commander from command zone
    CommanderStormEffect,
    /// `GravestormEffect`: copy the spell once per permanent put into a graveyard from the battlefield this turn
    GravestormEffect,
    /// `RevealHandTargetEffect`: target player reveals their hand
    RevealHandTargetEffect,
    /// `ReturnSourceAttachedToItEffect`: return this Aura from graveyard to battlefield attached to the entering creature
    ReturnSourceAttachedToItEffect,
    /// a Class gains level `level`
    SetClassLevelEffect {
        level: u32,
    },
    /// exile the target card from a graveyard; a token copy of it, except a 4/4 black Zombie
    TheScarabGodExileEffect,
    /// "return it to its owner's hand at the beginning of the next end step", for the card that died
    ReturnSourceToHandNextEndStepEffect,
    /// as it enters: choose a basic land type (a land with `MultiversalPassagePassageEffect` becomes it)
    ChooseBasicLandTypeEffect,
    /// as it enters: choose a creature type (Cavern of Souls), or one of these (`ChooseCreatureTypeEffect(outcome,
    /// SubType...)`: Dawn-Blessed Pennant)
    ChooseCreatureTypeEffect {
        #[serde(default)]
        only: Vec<String>,
    },
    /// as it enters (or as an effect): choose a player (`ChoosePlayerEffect`)
    ChoosePlayerEffect,
    /// a spell its conditional mana was spent on can't be countered (Cavern of Souls; the mana marks the spell)
    CavernOfSoulsCantCounterEffect,
    /// "This land is the chosen type." (applied as the type is chosen)
    MultiversalPassagePassageEffect,
    /// "you may discard up to `amount` cards. If you do, draw that many cards" (plus `plus`: "that many plus one")
    DiscardAndDrawThatManyEffect {
        amount: i32,
        #[serde(default)]
        plus: i32,
    },
    /// a static ability's effect: a creature dealt damage this turn by a source you controlled that would die is
    /// exiled instead
    EtchingOfKumanoReplacementEffect,
    /// exile this Saga, then return it to the battlefield transformed under your control
    ExileSagaAndReturnTransformedEffect,
    /// up to two creature cards with total mana value 4 or less from your graveyard onto the battlefield
    LivelyDirgeEffect,
    /// a 1/1 token copy of the source (offspring)
    OffspringEffect,
    /// the target loses all abilities for as long as the source remains on the battlefield
    LoseAllAbilitiesUntilSourceLeavesEffect,
    /// firebending: adds `amount` {R} that lasts until end of combat
    FirebendingEffect {
        /// a number, or Firebending X's value (`FirebendingAbility(DynamicValue)`)
        amount: Amount,
    },
    /// adds `amount` mana of one color its controller chooses (a resolving effect: always asked)
    AddManaOfAnyColorEffect {
        amount: u32,
    },
    /// a token that's a copy of the target permanent (or card), `number` of them, with the exceptions
    /// `applyAdditionsToToken` makes in this order
    CreateTokenCopyTargetEffect {
        #[serde(default)]
        number: Option<u32>,
        #[serde(default)]
        becomes_artifact: bool,
        #[serde(default)]
        not_legendary: bool,
        #[serde(default)]
        add_types: Vec<CardType>,
        #[serde(default)]
        haste: bool,
        #[serde(default)]
        flying: bool,
        #[serde(default)]
        power: Option<i32>,
        #[serde(default)]
        toughness: Option<i32>,
        #[serde(default)]
        only_subtype: Option<String>,
        #[serde(default)]
        add_subtypes: Vec<String>,
        #[serde(default)]
        only_color: Vec<Color>,
        #[serde(default)]
        abilities: Vec<AbilityDef>,
        /// "except it's legendary" (`setPermanentModifier(token -> token.addSuperType(LEGENDARY))`, after the rest)
        #[serde(default)]
        legendary: bool,
        #[serde(default)]
        tapped: bool,
        /// "the token enters tapped and attacking" (`tapped` and `attacking` both true): attacking a defender its
        /// controller chooses, as `Combat.addAttackingCreature` with no defender given asks
        #[serde(default)]
        attacking: bool,
    },
    /// `number` tokens that are copies of this permanent (or of it as it last was), tapped if it says so
    CreateTokenCopySourceEffect {
        #[serde(default)]
        number: Option<u32>,
        #[serde(default)]
        tapped: bool,
    },
    /// `EmpowerJaceEffect`: loyalty counters on a Jace token you control, first creating one if you control none
    EmpowerJaceEffect {
        amount: Amount,
        token: TokenDef,
    },
    /// earthbend N: the target land you control becomes a 0/0 creature with haste that's still a land, with N +1/+1
    /// counters; when it dies or is exiled, it returns to the battlefield tapped
    EarthbendTargetEffect {
        amount: Amount,
    },
    /// static: you may cast this card from your graveyard using its blitz ability
    TenaciousUnderdogEffect,
    /// static: creatures your opponents control can be targeted as though they didn't have hexproof
    NowhereToRunHexproofEffect,
    /// static: ward abilities of creatures your opponents control don't trigger
    NowhereToRunWardEffect,
    /// the source's creature types become these until it leaves the battlefield (`AddCardSubTypeSourceEffect`,
    /// `Duration.Custom`, not in addition)
    BecomesSubtypesSourceEffect {
        subtypes: Vec<String>,
    },
    /// the source has this base power and toughness until it leaves (layer 7b, `Duration.Custom`)
    SetBasePowerToughnessUntilLeavesEffect {
        power: i32,
        toughness: i32,
    },
    /// if the source is a Cleric: a deathtouch counter, and it becomes a Phyrexian Human Cleric with base 3/3
    EvolvedSleeperClericEffect,
    /// if the source is a Phyrexian: a +1/+1 counter, then you draw a card and lose 1 life
    EvolvedSleeperPhyrexianEffect,
    /// you have no maximum hand size (`MaximumHandSizeControllerEffect` set to `Integer.MAX_VALUE`)
    NoMaximumHandSizeEffect,
    /// players have no maximum hand size (the same effect, `TargetController.ANY`: Folio of Fancies)
    NoMaximumHandSizeAllEffect,
    /// each card of the filter in your graveyard has flashback, for its mana cost or `cost` (Lier, Disciple of the
    /// Drowned's and Iroh, Grand Lotus's own layer 6 effects: `addOtherAbility` of a `FlashbackAbility`);
    /// `your_turn`: only during your turn. Read by `Game::flashbacks`
    GraveyardFlashbackEffect {
        filter: Filter,
        #[serde(default)]
        cost: Option<String>,
        #[serde(default)]
        your_turn: bool,
    },
    /// spells can't be countered (Lier's rule-modifying effect on `COUNTER`: any spell, any controller)
    CantBeCounteredAllEffect,
    /// you don't lose the game for having 0 or less life (`DontLoseByZeroOrLessLifeEffect`,
    /// `setCanLoseByZeroOrLessLife(false)`)
    DontLoseByZeroOrLessLifeEffect,
    /// "{this} can't attack or block unless you pay `cost`" (`CantAttackBlockUnlessPaysSourceEffect`): asked as it's
    /// declared an attacker (`attack`) or a blocker (`block`)
    CantAttackBlockUnlessPaysSourceEffect {
        cost: String,
        attack: bool,
        block: bool,
        /// the creature it's attached to instead (`CantAttackBlockUnlessPaysAttachedEffect`: Oppressive Rays'
        /// "enchanted creature can't attack or block unless its controller pays {3}")
        #[serde(default)]
        attached: bool,
    },
    /// "it can't be regenerated this turn" (`CantRegenerateTargetEffect(Duration.EndOfTurn)`, a rule-modifying effect
    /// on `REGENERATE`): resolving, each target as it is then (`target`), whose regeneration shields don't work
    CantRegenerateTargetEffect {
        #[serde(skip)]
        target: Option<(crate::state::ObjId, u32)>,
    },
    /// "the next spell you cast this turn can't be countered" (Mistrise Village, Theorist's Proxy, Insist, Overmaster):
    /// with empty `filter`, the next spell after `nth`; with non-empty `filter`, the next matching spell you cast
    NextSpellCantBeCounteredEffect {
        #[serde(default)]
        nth: Option<u32>,
        #[serde(default)]
        filter: Filter,
    },
    /// your maximum hand size is `size` (`MaximumHandSizeControllerEffect(size, WhileOnBattlefield, SET)`), a
    /// number or a `DynamicValue` worked out as hands are checked (Midnight Oil's hour counters)
    MaximumHandSizeSetEffect {
        size: Amount,
    },
    /// you may activate the loyalty abilities of planeswalkers you control twice each turn (Oath of Teferi)
    LoyaltyAbilitiesTwiceEffect,
    /// destroy the target creature; if it wasn't attacking, its controller draws a card
    ProphesiedEndEffect,
    /// exile each opponent's graveyard
    SoulGuideLanternEffect,
    /// the attacking creature (the trigger's pointer) deals 1 damage to each opponent
    IngrisStingerquillEffect,
    /// other creatures you control enter with a +1/+1 counter for each opponent who lost life this turn
    GevScaledScorchEntersEffect,
    /// return the target creature card from your graveyard to the battlefield; it's exiled if it would die
    CantStayAwayEffect,
    /// activated abilities of artifacts, creatures and planeswalkers can't be activated
    ClarionConquerorEffect,
    /// return the target nonland permanent to its owner's hand; draw a card if you controlled it
    BoomerangBasicsEffect,
    /// deals damage to each player (you first) equal to the nonbasic lands they control
    SunspineLynxEffect,
    /// choose a card of the filter in your graveyard (if there is one) and return it to your hand
    ReturnCardChosenFromGraveyardEffect {
        filter: Filter,
        optional: bool,
    },
    /// reveal the top `amount`, put `pick` of the filter into your hand (asked first if optional), the rest into
    /// your graveyard
    RevealLibraryPickControllerEffect {
        amount: Amount,
        pick: usize,
        filter: Filter,
        optional: bool,
        /// where the picked cards go (the rest go to the graveyard)
        #[serde(default = "put_hand")]
        to: PutCards,
    },
    /// put the target card from a graveyard on top (or the bottom) of its owner's library
    PutOnLibraryTargetEffect {
        top: bool,
    },
    /// if you would gain life, you gain that much plus 1 instead
    GainPlusOneLifeReplacementEffect,
    /// the target player draws `draw` cards, then discards `discard`
    DrawDiscardTargetEffect {
        draw: i32,
        discard: i32,
    },
    /// the target player creates a token
    CreateTokenTargetEffect {
        token: TokenDef,
        /// how many each target player creates (one when absent)
        #[serde(default)]
        amount: Option<Amount>,
        /// they enter tapped (Thran Spider's Powerstones)
        #[serde(default)]
        tapped: bool,
    },
    /// the target player scries `amount`
    ScryTargetEffect {
        amount: Amount,
    },
    /// proliferate: the controller chooses any number of permanents and players with counters, then each gets
    /// another counter of each kind already there
    ProliferateEffect,
    /// populate: a token that's a copy of a creature token the controller chooses among theirs
    PopulateEffect,
    /// populate tapped and attacking (`PopulateEffect(true)`: Ghired, Conclave Exile)
    PopulateTappedAndAttackingEffect,
    /// as long as `amount` is less than `less_than`, this isn't a creature (a Theros god's devotion)
    /// reconfigure's static (`ReconfigureTypeEffect`): while attached to a permanent, it isn't a creature and has no
    /// creature types
    ReconfigureTypeEffect,
    /// bestow's static (`BestowTypeEffect`): while attached to a permanent, it's an Aura, not a creature, with no
    /// creature types
    BestowTypeEffect,
    /// craft (`CraftEffect`): the source, exiled as the ability's cost, returns to the battlefield transformed
    CraftEffect,
    /// reconfigure (`AttachEffect` of `ReconfigureAbility`): attach the source to the target creature, although the
    /// source is a creature
    ReconfigureAttachEffect,
    /// reconfigure's unattach (`ReconfigureUnattachEffect`): the source becomes unattached
    ReconfigureUnattachEffect,
    /// licid (`LicidEffect`): the source loses its Licid ability, becomes an Aura enchantment with enchant creature,
    /// and attaches to target creature; its controller may pay `end_cost` as a special action to end this effect
    LicidEffect {
        end_cost: String,
    },
    LoseCreatureTypeSourceEffect {
        amount: Amount,
        less_than: i32,
    },
    /// the permanents of `filter` attack each combat if able (a static, `AttacksIfAbleAllEffect`); resolving
    /// (`this_turn`, `Duration.EndOfTurn`), they attack this turn if able: those that haven't attacked this turn yet
    AttacksIfAbleAllEffect {
        filter: Filter,
        #[serde(default)]
        this_turn: bool,
    },
    /// resolving: the permanents of `filter` attack each combat if able until your next turn
    /// (`AttacksIfAbleAllEffect(filter, Duration.UntilYourNextTurn)`: Kardur, Doomscourge)
    AttacksIfAbleAllUntilYourNextTurnEffect {
        filter: Filter,
    },
    /// amass: with no Army, create `token` (a 0/0 Army) first; then `amount` +1/+1 counters on an Army the
    /// controller chooses, which becomes a `subtype` too
    AmassEffect {
        amount: Amount,
        subtype: String,
        token: TokenDef,
    },
    /// the targets don't untap during their controller's next untap step
    DontUntapInControllersNextUntapStepTargetEffect,
    /// this can block `amount` additional creatures (0: any number; `CanBlockAdditionalCreatureEffect`): a static,
    /// or resolved for the turn
    CanBlockAdditionalCreatureEffect {
        amount: i32,
        duration: Duration,
    },
    /// the permanents of `filter` can block `amount` additional creatures (0: any number)
    CanBlockAdditionalCreatureAllEffect {
        amount: i32,
        filter: Filter,
        duration: Duration,
    },
    /// the target can block `amount` additional creatures this turn (0: any number)
    CanBlockAdditionalCreatureTargetEffect {
        amount: i32,
    },
    /// all creatures of `filter` able to block this do so (a lure: `MustBeBlockedByAllSourceEffect`): a static, or
    /// resolved for the turn
    MustBeBlockedByAllSourceEffect {
        duration: Duration,
        filter: Filter,
    },
    /// all creatures able to block the target this turn do so
    MustBeBlockedByAllTargetEffect {
        end_of_combat: bool,
    },
    /// the target blocks this (the source) this turn (or combat) if able
    MustBeBlockedByTargetSourceEffect {
        end_of_combat: bool,
    },
    /// the target attacks this turn (or combat) if able
    AttacksIfAbleTargetEffect {
        end_of_combat: bool,
    },
    /// the creature this is attached to attacks each combat if able
    AttacksIfAbleAttachedEffect,
    /// this blocks each combat if able
    BlocksIfAbleSourceEffect,
    /// a static: the creature this is attached to blocks each combat if able (`BlocksIfAbleAttachedEffect`: Spirespine)
    BlocksIfAbleAttachedEffect,
    /// a static: all creatures able to block the attacking creature this is attached to do so
    /// (`MustBeBlockedByAllAttachedEffect`: Noble Quarry)
    MustBeBlockedByAllAttachedEffect,
    /// the creature this is attached to must be blocked by a creature matching `filter` if able
    MustBeBlockedByFilterAttachedEffect {
        filter: Filter,
    },
    /// the creature this is attached to must be blocked if able (`MustBeBlockedByAtLeastOneAttachedEffect`)
    MustBeBlockedByAtLeastOneAttachedEffect,
    /// flip a coin, calling it (`PlayerImpl.flipCoin`, winnable): `won` if you win the flip, else `lost`
    FlipCoinEffect {
        won: Vec<EffectDef>,
        lost: Vec<EffectDef>,
    },
    /// flip a coin until you lose a flip (`FlipUntilLoseEffect`)
    FlipUntilLoseEffect,
    /// after this phase, `amount` additional combat phases (`AdditionalCombatPhaseEffect`)
    AdditionalCombatPhaseEffect {
        amount: u32,
    },
    /// in a main phase: after the postcombat main phase, an additional combat phase followed by an additional main
    /// phase (`AddCombatAndMainPhaseEffect`, which adds them after the postcombat main phase whichever main it is)
    AddCombatAndMainPhaseEffect,
    /// this doesn't untap during its controller's next untap step
    DontUntapInControllersNextUntapStepSourceEffect,
    /// the targets don't untap during their controller's untap step for as long as the source stays tapped
    DontUntapAsLongAsSourceTappedEffect,
    /// the targets don't untap during their controller's untap step while the source stays on the battlefield
    /// (`duration` "WhileOnBattlefield") or under its controller ("WhileControlled")
    DontUntapInControllersUntapStepTargetEffect {
        duration: String,
    },
    /// the permanents of `filter` (`controller` "you": the source's controller's) don't untap during their controllers'
    /// untap steps: as a static while the source is on the battlefield; resolved, `UntilYourNextTurn`: during the
    /// next untap step of the controller's turn
    DontUntapInControllersUntapStepAllEffect {
        duration: Duration,
        controller: String,
        filter: Filter,
    },
    /// you win the game: each opponent loses it (`PlayerImpl.won`)
    WinGameSourceControllerEffect,
    /// you lose the game (`PlayerImpl.lost`; the state-based check then ends a game with one player left)
    LoseGameSourceControllerEffect,
    /// airbend the targets (`AirbendTargetEffect`): exile them (permanents or spells); each card's owner may cast it
    /// from exile for as long as it stays there by paying {2} rather than its mana cost
    AirbendTargetEffect,
    /// monstrosity N (`BecomeMonstrousSourceEffect`): if the source isn't monstrous, N +1/+1 counters on it (X: the
    /// X paid) and it becomes monstrous, which triggers its "when this becomes monstrous"
    BecomeMonstrousSourceEffect {
        amount: Amount,
    },
    /// "as this enters, choose Khans or Dragons" (`ChooseModeEffect`): one of `modes`, kept on the permanent
    ChooseModeEffect {
        modes: Vec<String>,
    },
    /// bolster: `amount` +1/+1 counters on the creature you control with the least toughness (chosen among ties)
    BolsterEffect {
        amount: Amount,
    },
    /// renown: `amount` +1/+1 counters on the source, which becomes renowned (`BecomesRenownedSourceEffect`)
    BecomesRenownedSourceEffect {
        amount: i32,
    },
    /// read ahead: a Saga enters with the number of lore counters its controller chooses, 1 to `max`
    /// (`SagaLoreCountersEffect`)
    SagaReadAheadEffect {
        max: u32,
    },
    /// riot: the creature enters with a +1/+1 counter or, the controller's choice, haste (`RiotReplacementEffect`)
    RiotEffect,
    /// fabricate: `amount` +1/+1 counters on the source or, the controller's choice, `amount` Servo tokens
    FabricateEffect {
        amount: i32,
        token: TokenDef,
    },
    /// endure: `amount` +1/+1 counters on the source while it's still there or, the controller's choice, an
    /// `amount`/`amount` Spirit `token` (`EndureSourceEffect.doEndure`)
    EndureSourceEffect {
        amount: Amount,
        token: TokenDef,
    },
    /// decayed's "sacrifice it at end of combat" (`AtTheEndOfCombatDelayedTriggeredAbility`)
    SacrificeSourceAtEndOfCombatEffect,
    /// "at end of combat, …" (`CreateDelayedTriggeredAbilityEffect` with `AtTheEndOfCombatDelayedTriggeredAbility`
    /// of any effects): they resolve from the source as it was, at the next end of combat
    CreateEndOfCombatDelayedEffect {
        effects: Vec<EffectDef>,
        rule: String,
        /// the creating ability's first targets are its effects' (`CreateDelayedTriggeredAbilityEffect`'s copied
        /// targets, as fixed targets: Scrappy Bruiser's "return that creature")
        #[serde(default)]
        copy_targets: bool,
        /// `END_COMBAT_STEP_POST`: fires when the end of combat step ends (`TolarianEntrancerDelayedTriggeredAbility`)
        #[serde(default)]
        post_end_combat: bool,
    },
    /// unleash: it may enter with a +1/+1 counter (`UnleashReplacementEffect`); with one, it can't block
    UnleashEffect,
    /// recruit: draw a card, then discard a card; a nonland card discarded makes a `token` (a Human Soldier)
    RecruitEffect {
        token: TokenDef,
    },
    /// connive: the target's controller draws a card, then discards a card; a +1/+1 counter on it for each nonland
    /// card discarded (`ConniveSourceEffect.connive`)
    ConniveTargetEffect,
    /// Blade of the Bloodchief: a +1/+1 counter on the equipped creature, two if it's a Vampire
    BladeOfTheBloodchiefEffect,
    /// Edifice of Authority: until your next turn, the target can't attack or block and its activated abilities
    /// can't be activated
    EdificeOfAuthorityEffect,
    /// tap the permanent the source is attached to
    TapEnchantedEffect,
    /// prevent all damage that would be dealt to the source this turn
    PreventAllDamageToSourceEffect,
    /// prevent the next `amount` damage that would be dealt to the source this turn (`PreventDamageToSourceEffect`)
    PreventDamageToSourceEffect {
        amount: i32,
    },
    /// choose a permanent of the filter: prevent all combat damage it would deal this turn (Ajani's Aid)
    PreventCombatDamageByChosenEffect {
        filter: Filter,
    },
    /// tap every permanent of the filter
    TapAllEffect {
        filter: Filter,
    },
    /// tap every permanent of `filter` controlled by target player (`Mistbind Clique`)
    TapAllTargetPlayerControlsEffect {
        filter: Filter,
    },
    /// an overloaded spell's target effect (`OverloadedEffect`): once, on every permanent of the target's filter
    /// (not targeted)
    OverloadedEffect {
        effect: Box<EffectDef>,
        filter: Filter,
    },
    /// reveal cards from the top until one of the filter: it goes to your hand, the rest on the bottom at random
    RevealUntilToHandEffect {
        filter: Filter,
    },
    /// gain control of every permanent of the filter the target player controls (for the rest of the game)
    GainControlAllControlledTargetEffect {
        filter: Filter,
    },
    /// gain control of the target permanents for `duration` (EndOfTurn, Forever, WhileControlled, UntilSourceLeaves)
    GainControlTargetEffect {
        duration: String,
    },
    /// the first target's controller (as it last was) is dealt `amount` damage
    DamageTargetControllerEffect {
        amount: Amount,
    },
    /// the first target's controller loses `amount` life
    LoseLifeTargetControllerEffect {
        amount: Amount,
    },
    /// the first target's controller draws `amount` cards
    DrawCardTargetControllerEffect {
        amount: Amount,
    },
    /// `first` damage to the target permanent and `second` to its controller
    DamageTargetAndTargetControllerEffect {
        first: i32,
        second: i32,
    },
    /// you sacrifice `amount` permanents of the filter
    SacrificeControllerEffect {
        filter: Filter,
        amount: Amount,
    },
    /// return `amount` permanents of the filter you control to their owner's hand
    ReturnToHandChosenControlledPermanentEffect {
        filter: Filter,
        amount: usize,
    },
    /// reveal the top two: the lands onto the battlefield, the rest into your hand
    NissaNaturesArtisanEffect,
    /// exile the top card; until end of turn you may play it without paying its mana cost
    OraclesVaultFreeEffect,
    /// look at the top X cards: one into your hand, the rest on the bottom in any order
    MerchantsDockhandEffect,
    /// remove the flood counters; none removed: a flood counter and draw a card, else add {C}{G}{U}
    BountyOfTheLuxaEffect,
    /// Believe: the top card of your library onto the battlefield if it's a creature card and you choose to, else
    /// into your hand
    BelieveEffect,
    /// `UntapTargetEffect` with `EachTargetPointer`: every target's permanents untap
    UntapEachTargetEffect,
    /// `ReturnToHandTargetEffect` with an `EachTargetPointer`: every target of each of its targets (Aether Tradewinds)
    ReturnToHandEachTargetEffect,
    /// Nissa's Encouragement: a Forest, a Brambleweft Behemoth and a Nissa, Genesis Mage from your library (and the
    /// ones not found there, from your graveyard) into your hand
    NissasEncouragementEffect,
    /// sacrifice the target at the beginning of the next end step (Hazoret's Favor)
    SacrificeTargetNextEndStepEffect,
    /// reveal the top card: a permanent card may go onto the battlefield, else it may go on the bottom
    AidFromTheCowlEffect,
    /// reveal until a nonland card with mana value 3 or less, which may be cast free; the rest go on the bottom
    TreasureKeeperEffect,
    /// the permanent the source is attached to doesn't untap in its controller's untap step (a static's)
    DontUntapInControllersUntapStepEnchantedEffect,
    /// a static (layer 2): you control the permanent the source is attached to (`ControlEnchantedEffect`)
    ControlEnchantedEffect,
    /// a static (layer 6): the creature the source is attached to loses all abilities (`LoseAllAbilitiesAttachedEffect`)
    LoseAllAbilitiesAttachedEffect,
    /// discard your hand, then draw that many cards
    DiscardHandDrawSameNumberSourceEffect,
    /// this must be blocked if able (a static's)
    MustBeBlockedByAtLeastOneSourceEffect,
    /// the "legend rule" doesn't apply to permanents of the filter (a static's `LegendRuleDoesntApplyEffect`: their
    /// `setLegendRuleApplies(false)`)
    LegendRuleDoesntApplyEffect {
        filter: Filter,
    },
    /// the "legend rule" doesn't apply to permanents of the filter until end of turn (`LegendRuleDoesntApplyEffect`
    /// with `.setDuration(Duration.EndOfTurn)`: Hall of Echoes)
    LegendRuleDoesntApplyUntilEotEffect {
        filter: Filter,
    },
    /// this can't be blocked except by `amount` or more creatures (a static's `CantBeBlockedByOneEffect`: its
    /// `setMinBlockedBy`, as menace's is 2)
    CantBeBlockedByOneEffect {
        amount: i32,
    },
    /// the permanents of the filter can't be blocked except by `amount` or more creatures (a static's
    /// `CantBeBlockedByOneAllEffect`: their `setMinBlockedBy`)
    CantBeBlockedByOneAllEffect {
        amount: i32,
        filter: Filter,
    },
    /// untap each permanent of the filter
    UntapAllEffect {
        filter: Filter,
    },
    /// this can't attack alone (a static's)
    CantAttackAloneSourceEffect,
    /// the creature this is attached to can't attack alone (`CantAttackAloneAttachedEffect`: Sightless Brawler)
    CantAttackAloneAttachedEffect,
    /// this can't block alone (a static's)
    CantBlockAloneSourceEffect,
    /// you may tap the target permanent, or untap it if it's tapped
    MayTapOrUntapTargetEffect,
    /// you get `amount` {E} (energy counters)
    GetEnergyCountersControllerEffect {
        amount: Amount,
    },
    /// search your library and/or graveyard for a card of the filter, reveal it, put it into your hand; shuffle if
    /// the library was searched (`both`: the library is searched without asking)
    SearchLibraryGraveyardPutInHandEffect {
        filter: Filter,
        #[serde(default)]
        both: bool,
    },
    /// Shifting Woodland: the source becomes a copy of the target card in your graveyard until end of turn
    ShiftingWoodlandCopyEffect,
    /// Emrakul, the Promised End: you control the target opponent during their next turn; then they take an extra
    /// turn
    EmrakulThePromisedEndGainControlEffect,
    /// Ugin's Labyrinth: you may exile a colorless card with mana value 7 or more from your hand, with the source
    UginsLabyrinthExileEffect,
    /// Ugin's Labyrinth: the cards exiled with the source go to their owner's hand
    UginsLabyrinthReturnEffect,
    /// adds `amount` mana of `color` (none: {C}) to the controller's pool, counted as it resolves
    /// (`DynamicManaEffect`: Neheb's {R} for each life opponents lost)
    DynamicManaEffect {
        #[serde(default)]
        color: Option<Color>,
        amount: Amount,
    },
    /// adds mana to the controller's pool (WUBRG, then colorless)
    BasicManaEffect {
        #[serde(default)]
        colored: [u32; 5],
        #[serde(default)]
        colorless: u32,
        /// it stays in the pool until end of turn (`UntilEndOfTurnManaEffect`: "until end of turn, you don't lose
        /// this mana as steps and phases end")
        #[serde(default)]
        until_end_of_turn: bool,
    },
    /// the target permanent's controller (as it last was) creates `amount` tokens
    CreateTokenControllerTargetEffect {
        token: TokenDef,
        amount: u32,
        tapped: bool,
    },
    /// returns every permanent of the filter to its owner's hand
    ReturnToHandFromBattlefieldAllEffect {
        filter: Filter,
    },
    /// the controller discards their hand
    DiscardHandControllerEffect,
    /// mill `amount`, then put a milled card of the filter into your hand (up to one if optional)
    MillThenPutInHandEffect {
        amount: Amount,
        filter: Filter,
        optional: bool,
        /// what happens if no card is put into the hand (Ainok Wayfarer's +1/+1 counter)
        #[serde(default)]
        otherwise: Option<Box<EffectDef>>,
        /// up to this many cards go to the hand (`maxReturnedCard`, Smuggler's Surprise's two)
        #[serde(default = "one")]
        max: usize,
    },
    /// a spell costs `per` less (or `mana` less) for each of `amount` (`SpellCostReductionForEachSourceEffect`)
    SpellCostReductionForEachSourceEffect {
        per: i32,
        amount: Amount,
        #[serde(default)]
        mana: Option<String>,
    },
    /// `RippleEffect`: reveal top `n` cards, optionally cast same-name cards for free, bottom the rest
    RippleEffect {
        n: u32,
    },
    /// `HauntEffect`: exile this card from graveyard haunting target creature
    HauntExileEffect,
    /// `NextSpellCastHasAbilityEffect`: grant `ability` to the next matching spell cast this turn
    NextSpellCastHasAbilityEffect {
        ability: Box<AbilityDef>,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        target_player: bool,
    },
    /// `TimeTravelEffect`: add or remove a time counter on each suspended card you own / permanent with time counters
    TimeTravelEffect,
    /// `RadiationEffect`: mill equal to rad counters; for each nonland milled, lose 1 life and remove 1 rad counter
    RadiationEffect,
    /// `RedirectDamageFromSourceToTargetEffect`: redirect damage dealt to source to target until EOT
    RedirectDamageFromSourceToTargetEffect {
        amount: i32,
        #[serde(default)]
        one_usage: bool,
    },
    /// Lovestruck Beast: this can't attack unless you control a 1/1 creature
    LovestruckBeastEffect,
    /// Bloodletter of Aclazotz: an opponent who would lose life during your turn loses twice that much instead
    BloodletterOfAclazotzEffect,
    /// `StationAbilityEffect`: charge counters on the source equal to the power of the creatures the cost tapped
    StationEffect,
    /// the target opponent exiles a creature they control and their graveyard (Strategic Betrayal)
    StrategicBetrayalEffect,
    /// the target opponent sacrifices a creature, an enchantment and a planeswalker; for each they can't, they lose
    /// 2 life and you draw (Invoke Despair)
    InvokeDespairEffect,
    /// discard a card unless you attacked this turn (Chart a Course)
    ChartACourseEffect,
    /// exile each other nonland permanent with mana value 2 or less until this leaves (Temporary Lockdown)
    TemporaryLockdownEffect,
    /// exile all artifacts and creatures with mana value 2 or less until this leaves
    PinnacleStarcageExileEffect,
    /// modal reflexive trigger (`DoWhenCostPaid` with `ReflexiveTriggeredAbility` modes: Caesar, Legion's Emperor,
    /// Hylda of the Icy Crown, Voltstorm Angel)
    DoWhenCostPaidModal {
        cost: Vec<CostDef>,
        message: String,
        rule: String,
        #[serde(default)]
        targets: Vec<TargetDef>,
        effects: Vec<EffectDef>,
        #[serde(default)]
        modes: Vec<ModeDef>,
        #[serde(default)]
        mode_count: Option<Box<ModeCount>>,
        #[serde(default = "yes")]
        optional: bool,
        #[serde(default)]
        mana_first: bool,
    },
    /// the controller may pay `cost` (asked with `message`); when they do, a reflexive trigger (`DoWhenCostPaid`)
    DoWhenCostPaid {
        cost: Vec<CostDef>,
        message: String,
        rule: String,
        #[serde(default)]
        targets: Vec<TargetDef>,
        effects: Vec<EffectDef>,
        /// false: paid without asking (`DoWhenCostPaid(…, false)`)
        #[serde(default = "yes")]
        optional: bool,
        /// a `CompositeCost` of mana and another cost: the mana is paid first (`CompositeCost.pay`)
        #[serde(default)]
        mana_first: bool,
    },
    /// a counter on the source (while it's still there), then a reflexive trigger: "when you do, if …"
    AddCounterSourceReflexiveEffect {
        counter: CounterDef,
        rule: String,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        effects: Vec<EffectDef>,
    },
    /// the cards it exiled go to their owners' graveyards, then a `token` for each one that did
    PinnacleStarcageTokenEffect {
        token: TokenDef,
    },
    /// a static ability's effect: spells of the filter you control can't be countered
    CantBeCounteredControlledEffect {
        filter: Filter,
        duration: Duration,
    },
    /// a static ability's effect: creatures entering the battlefield don't cause abilities to trigger (Torpor Orb);
    /// with `entering`, permanents of that filter (and, `or_dying`, dying: Hushbringer), and with `triggering`, only
    /// abilities of permanents of that filter (Elesh Norn, Mother of Machines' "permanents your opponents control")
    DontCauseTriggerEffect {
        #[serde(default)]
        entering: Option<Filter>,
        #[serde(default)]
        or_dying: bool,
        #[serde(default)]
        triggering: Option<Filter>,
    },
    /// a static ability's effect: each player of `who` can't cast more than one spell (`noncreature`: noncreature
    /// spell, Deafening Silence) each turn
    CantCastMoreThanOneSpellEffect {
        who: String,
        #[serde(default)]
        noncreature: bool,
    },
    /// players of `who` can't cast spells of `filter` from `zones` (`not_hand`: from anywhere but their hand), nor
    /// (`activations`) activate abilities of cards there (Grafdigger's Cage, Drannith Magistrate, Ashes of the
    /// Abhorrent)
    CantCastFromZonesEffect {
        who: String,
        #[serde(default)]
        zones: Vec<String>,
        #[serde(default)]
        not_hand: bool,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        activations: bool,
    },
    /// cards of `filter` in graveyards (and libraries, `library`) can't enter the battlefield (Grafdigger's Cage)
    CardsCantEnterEffect {
        filter: Filter,
        #[serde(default)]
        library: bool,
    },
    /// permanents of `filter` (as seen by the effect's controller, now) can't be blocked by creatures of `blockers`
    /// this turn (Legion Loyalist)
    CantBeBlockedByAllEffect {
        filter: Filter,
        blockers: Filter,
    },
    /// your opponents can't cast spells this turn (Silence)
    OpponentsCantCastThisTurnEffect,
    /// a nontoken creature that would enter the battlefield without being cast is exiled instead: while this static
    /// ability's source is on the battlefield (Containment Priest), or this turn when it resolves (Mistcaller)
    ExileUncastCreaturesEffect,
    /// your opponents can't cast spells during your turn (Voice of Victory)
    CantCastDuringYourTurnEffect,
    /// during your turn, your opponents can't cast spells or activate abilities of artifacts, creatures, or
    /// enchantments (Grand Abolisher)
    CantCastOrActivateOpponentsYourTurnEffect,
    /// equip abilities you activate that target this cost {amount} less (Fervent Champion)
    ReduceCostEquipTargetSourceEffect {
        #[serde(default)]
        amount: u32,
    },
    /// a static ability's effect: permanents of the filter enter tapped
    PermanentsEnterBattlefieldTappedEffect {
        filter: Filter,
    },
    /// spell/ability effect: permanents of the filter enter tapped this turn (`PermanentsEnterBattlefieldTappedEffect(..., Duration.EndOfTurn / Duration.UntilYourNextTurn)`)
    PermanentsEnterBattlefieldTappedThisTurnEffect {
        filter: Filter,
        #[serde(default)]
        until_next_turn: bool,
    },
    /// static: each nonland card in your hand without foretell has foretell ({2} less) (`ForetellAbility.makeAddForetellEffect`)
    AddForetellToHandEffect,
    /// static: each creature card in your graveyard has scavenge equal to its mana cost (`GiveScavengeContinuousEffect`)
    GiveScavengeEffect,
    /// static: Sagas you control have read ahead (`SagaAbility.makeGainReadAheadAbility`)
    GainReadAheadEffect,
    /// you may cast this card from your graveyard as an Adventure (`MayCastFromGraveyardAsAdventureEffect`)
    MayCastFromGraveyardAsAdventureEffect,
    /// add `amount` mana in any combination of `colors` (or any colors if empty) (`AddManaInAnyCombinationEffect`)
    AddManaInAnyCombinationEffect {
        amount: Amount,
        #[serde(default)]
        colors: Vec<Color>,
    },
    /// delayed trigger at next `step` (upkeep/draw): run `effect` unless affected player pays `cost` (`UnlessPaysDelayedEffect`)
    UnlessPaysDelayedEffect {
        cost: Box<CostDef>,
        effect: Box<EffectDef>,
        step: String,
        #[serde(default)]
        affected_player_step: bool,
        #[serde(default)]
        rule: String,
    },
    /// static: at most `max` creatures can attack you each combat (`ChangeMaxNumberThatCanAttackSourceEffect`)
    ChangeMaxNumberThatCanAttackSourceEffect {
        max: u32,
    },
    /// static: each player may attack only the nearest opponent in the chosen direction (`PlayerCanOnlyAttackInDirectionRestrictionEffect`)
    PlayerCanOnlyAttackInDirectionRestrictionEffect,
    /// controller skips their next draw step (`SkipNextDrawStepControllerEffect`)
    SkipNextDrawStepControllerEffect,
    /// target player skips their next draw step (`SkipNextDrawStepTargetEffect`)
    SkipNextDrawStepTargetEffect,
    /// static: players skip their untap steps (`SkipUntapStepEffect`)
    SkipUntapStepEffect,
    /// static: planeswalkers matching `filter` don't die from 0 loyalty (`ZeroLoyaltyRuleDoesntApplyEffect`)
    ZeroLoyaltyRuleDoesntApplyEffect {
        filter: Filter,
    },
    /// static on Aura: enchanted creature can only attack alone (`CanAttackOnlyAloneEffect`)
    CanAttackOnlyAloneEffect,
    /// matching creatures can't attack this turn (`CantAttackAllEffect(Duration.EndOfTurn, filter)`)
    CantAttackAllThisTurnEffect {
        filter: Filter,
    },
    /// matching creatures can't attack you until your next turn (`CantAttackYouAllEffect(Duration.UntilYourNextTurn, filter)`)
    CantAttackYouAllUntilNextTurnEffect {
        filter: Filter,
    },
    /// source can't be blocked by matching creatures this combat (`CantBeBlockedByAllSourceEffect(filter, Duration.EndOfCombat)`)
    CantBeBlockedByAllSourceThisCombatEffect {
        filter: Filter,
    },
    /// target creature can't attack or block for as long as you control source (`CantAttackBlockTargetEffect(Duration.WhileControlled)`)
    CantAttackBlockTargetWhileControlledEffect,
    /// prevent the next `amount` damage that would be dealt to attached creature this turn (`PreventDamageToAttachedEffect`)
    PreventDamageToAttachedThisTurnEffect {
        amount: i32,
    },
    /// give players matching `controller` `amount` counters of `counter` (`AddCountersPlayersEffect` dynamic / attached)
    AddCountersPlayersDynamicEffect {
        counter: String,
        amount: Amount,
        controller: String,
    },
    /// static in Stack zone: spell has split second if kicked (`Molten Disaster`)
    SplitSecondIfKickedEffect,
    /// static: your devotion to each color is increased by 1 (`DevotionCount.IncreaseDevotionAbility`)
    IncreaseDevotionEffect,
    /// until end of turn, creatures matching `filter` lose `ability` and can't have or gain it (`CreaturesCantGetOrHaveAbilityEffect`)
    CreaturesCantGetOrHaveAbilityThisTurnEffect {
        ability: Box<AbilityDef>,
        filter: Filter,
    },
    /// until end of turn, creatures you control matching `filter` assign combat damage by toughness (`CombatDamageByToughnessControlledEffect`)
    CombatDamageByToughnessControlledThisTurnEffect {
        filter: Filter,
    },
    /// until end of turn, permanents matching `filter` with source's chosen subtype gain `ability` (`GainAbilityAllOfChosenSubtypeEffect`)
    GainAbilityAllOfChosenSubtypeThisTurnEffect {
        ability: Box<AbilityDef>,
        filter: Filter,
    },
    /// counter each spell matching `filter` (`OverloadAbility` of `CounterTargetEffect`)
    CounterAllSpellsEffect {
        filter: Filter,
    },
    /// deal `amount` damage to target creature; excess damage is dealt to its controller (`DamageWithExcessEffect`)
    DamageWithExcessDynamicEffect {
        amount: Amount,
    },
    /// deal `amount` damage to the permanent this Aura/Equipment is attached to (`DamageAttachedEffect`)
    DamageAttachedDynamicEffect {
        amount: Amount,
    },
    /// static: spells of source's chosen card type cost `amount` less (`SpellsCostReductionAllOfChosenCardTypeEffect`)
    SpellsCostReductionChosenCardTypeEffect {
        amount: u32,
        #[serde(default)]
        you_only: bool,
    },
    /// static: spells matching `filter` cost `amount` less for all players (`SpellsCostReductionAllEffect`)
    SpellsCostReductionAllEffect {
        filter: Filter,
        amount: u32,
    },
    /// static: permanents matching `filter` lose all abilities (`LoseAllAbilitiesAllEffect(Duration.WhileOnBattlefield)`)
    LoseAllAbilitiesAllStaticEffect {
        filter: Filter,
    },
    /// spells matching `filter` you control can't be countered by spells matching `source_filter` (`Autumn's Veil`)
    CantBeCounteredBySourceControlledEffect {
        filter: Filter,
        source_filter: Filter,
        duration: Duration,
    },
    /// matching attackers can't be blocked by matching blockers this turn (`CantBeBlockedByCreaturesAllEffect`)
    CantBeBlockedByAllThisTurnEffect {
        attacker_filter: Filter,
        blocker_filter: Filter,
    },
    /// prevent all damage a source of your choice matching `filter` would deal this turn (`Burrenton Forge-Tender`)
    PreventAllDamageByChosenEffect {
        filter: Filter,
    },
    /// tap source unless you pay `cost` (`TapSourceUnlessPaysEffect(cost, false)`)
    TapSourceUnlessPaysCostEffect {
        cost: Box<CostDef>,
    },
    /// reveal cards from top of library until matching `filter`, put onto battlefield (`Raph & Mikey`)
    RevealUntilToBattlefieldEffect {
        filter: Filter,
        #[serde(default)]
        tapped_and_attacking: bool,
    },
    /// static: spells matching `filter` cast by `who` that target source cost `amount` more/less (`Elderwood Scion`, `Spellwild Ouphe`)
    SpellsCostModTargetingSourceEffect {
        amount: i32,
        filter: Filter,
        who: String,
    },
    /// static: source can't attack unless you pay `cost` (`Floodtide Serpent`)
    CantAttackUnlessPaysCostSourceEffect {
        cost: Box<CostDef>,
    },
    /// until end of turn, permanents matching `filter` can't be targeted by spells/abilities matching `source_filter` (`Autumn's Veil`)
    CantBeTargetedAllThisTurnEffect {
        filter: Filter,
        source_filter: Filter,
    },
    /// until end of turn, you may play cards matching `filter` from the top of your library (`The Belligerent`)
    PlayFromTopOfLibraryThisTurnEffect {
        filter: Filter,
    },
    /// until your next turn, spells matching `filter` cast by `who` cost `amount` more (`Tax Collector`)
    SpellsCostIncreasingUntilYourNextTurnEffect {
        amount: u32,
        filter: Filter,
        who: String,
    },
    /// target player reveals `reveal` cards from their hand; you choose `choose` of them to discard (`Noggin Whack`)
    DiscardYouChooseFromRevealedEffect {
        reveal: usize,
        choose: usize,
    },
    /// source can't be regenerated this turn (`CantBeRegeneratedSourceEffect(Duration.EndOfTurn)`)
    CantBeRegeneratedSourceEffect,
    /// a static ability's effect: players can't gain life
    CantGainLifeAllEffect,
    /// players can't gain life this turn (`CantGainLifeAllEffect(Duration.EndOfTurn)` as a spell's effect)
    CantGainLifeThisTurnEffect,
    /// return the source from its graveyard to the battlefield (`tapped`: Reassembling Skeleton)
    ReturnSourceFromGraveyardToBattlefieldEffect {
        #[serde(default)]
        tapped: bool,
    },
    /// return `{this}` from exile to the battlefield under your control (`ReturnSourceFromExileToBattlefieldEffect`:
    /// Torrent Elemental)
    ReturnSourceFromExileToBattlefieldEffect {
        #[serde(default)]
        tapped: bool,
    },
    /// put the source card (a dies trigger's graveyard card) on top of or under its owner's library
    PutOnLibrarySourceEffect {
        top: bool,
    },
    /// damage can't be prevented (`DamageCantBePreventedEffect`, `Leyline of Punishment`, `Malignus`):
    /// by default (when `all` and `source_only` are false), combat damage from sources you control;
    /// with `all`, all damage; with `source_only`, damage from the static's source
    DamageCantBePreventedEffect {
        duration: Duration,
        #[serde(default)]
        all: bool,
        #[serde(default)]
        source_only: bool,
    },
    /// exiles the targets
    ExileTargetEffect,
    /// madness's trigger: its owner may cast it from exile by paying `cost` (and `life` life) rather than its mana
    /// miracle: the delayed trigger cast for the card's miracle cost (`MiracleStaticCostCastEffect`)
    MiracleCastEffect {
        cost: String,
    },
    /// cost; if they don't, it goes to the graveyard (`MadnessCastEffect`, `MadnessTriggeredAbility.resolve`)
    MadnessCastEffect {
        cost: String,
        #[serde(default)]
        life: i32,
    },
    /// awaken's: the spell's last target (a land you control) becomes a 0/0 Elemental creature with haste for good,
    /// still a land, and gets `amount` +1/+1 counters (`AwakenEffect`)
    AwakenEffect {
        amount: i32,
    },
    /// discover N: exile cards from the top of your library until a nonland card with mana value N or less; cast it
    /// without paying its mana cost or put it into your hand; the rest on the bottom in a random order
    DiscoverEffect {
        amount: i32,
    },
    /// cascade: exile cards from the top of your library until a nonland card with mana value less than the source
    /// spell's mana value; you may cast it without paying its mana cost; the rest on the bottom in a random order
    CascadeEffect,
    /// a static: this assigns combat damage equal to its toughness rather than its power
    CombatDamageByToughnessSourceEffect {
        duration: Duration,
    },
    /// a static: each creature of the filter you control assigns combat damage equal to its toughness
    /// (`CombatDamageByToughnessControlledEffect`)
    CombatDamageByToughnessControlledEffect {
        filter: Filter,
    },
    /// a static: the creature this is attached to assigns combat damage equal to its toughness
    /// (`CombatDamageByToughnessAttachedEffect`, Gauntlets of Light)
    CombatDamageByToughnessAttachedEffect,
    /// a static: each creature assigns combat damage equal to its toughness (`CombatDamageByToughnessAllEffect`)
    CombatDamageByToughnessAllEffect,
    /// backup: +1/+1 counters on the target creature; another creature gains these abilities until end of turn
    BackupEffect {
        amount: i32,
        #[serde(default)]
        abilities: Vec<AbilityDef>,
    },
    /// unearth: this card from your graveyard onto the battlefield; it gains haste, it's exiled at the beginning of
    /// the next end step or if it would leave the battlefield (`UnearthAbility`'s three effects)
    UnearthEffect,
    /// the source gains the ability for as long as it's on the battlefield (`GainAbilitySourceEffect`, `Custom`)
    GainAbilityPermanentlyEffect {
        ability: Box<AbilityDef>,
    },
    /// activated abilities (not mana abilities) of sources with the source's chosen name can't be activated
    PithingNeedleEffect,
    /// "Activated abilities of sources with the chosen name can't be activated" (mana abilities too: Phyrexian
    /// Revoker)
    PhyrexianRevokerEffect,
    /// Emry: you may cast the target (a nonland card in your graveyard) this turn; `then_exile`: if it would be put
    /// into your graveyard this turn, exile it instead (`MayCastTargetCardEffect(Duration.EndOfTurn, true)`: Jace,
    /// Telepath Unbound)
    MayCastTargetFromGraveyardThisTurnEffect {
        #[serde(default)]
        then_exile: bool,
    },
    /// converge: exile the target nonland permanent if its mana value is at most the colors spent to cast this
    PrismaticEndingEffect,
    /// target player exiles a card from their graveyard
    RelicOfProgenitusEffect,
    /// `ExileAndGainLifeEqualPowerTargetEffect`: exile the target; its controller gains life equal to its power
    ExileAndGainLifeEqualPowerTargetEffect,
    /// `ExileThenReturnTargetEffect`: exile the targets, then return them under their owner's control
    ExileThenReturnTargetEffect,
    /// exile target, return it, then if any returned permanent matches `filter`, draw a card (`SplashPortalDrawEffect`)
    ExileThenReturnDrawIfEffect {
        filter: Filter,
    },
    /// flip this permanent and apply its flip-side token characteristics (`FlipSourceEffect`)
    FlipSourceEffect {
        token: TokenDef,
    },
    /// `FadingAbility`: remove a fade counter from this; if you can't, sacrifice it
    FadingUpkeepEffect,
    /// `ModularAbility`: put item.x +1/+1 counters on the target artifact creature
    ModularEffect,
    /// `PutSavedPermanentCountersTargetEffect`: put all counters from the permanent that left/died onto target permanent
    PutSavedPermanentCountersTargetEffect,
    /// `BecomesMonarchSourceEffect`: you become the monarch
    BecomesMonarchSourceEffect,
    /// `BecomesMonarchTargetEffect`: target player becomes the monarch
    BecomesMonarchTargetEffect,
    /// `GainAbilityPairedEffect`: source and its soulbond partner gain `ability`
    GainAbilityPairedEffect {
        ability: Box<AbilityDef>,
    },
    /// `ClashEffect`: clash with an opponent
    ClashEffect,
    /// `DoIfClashWonEffect`: clash with an opponent; if you win, apply `effect`
    DoIfClashWonEffect {
        effect: Box<EffectDef>,
        #[serde(default)]
        set_target_pointer: bool,
    },
    /// `TakeTheInitiativeEffect`: you take the initiative
    TakeTheInitiativeEffect,
    /// `InitiativeUndercityEffect`: target player ventures into Undercity
    InitiativeUndercityEffect,
    /// `ThroneOfTheDeadThreeEffect`: reveal top 10, put creature onto bf with 3 +1/+1 counters and hexproof, shuffle
    ThroneOfTheDeadThreeEffect,
    /// `TheRingTemptsYouEffect`: the Ring tempts you
    TheRingTemptsYouEffect,
    /// `SquadEffectETB`: create `item.x` token copies of the source
    SquadEffectETB,
    /// `TheRingEmblem` level 3: schedule target blocker to be sacrificed at end of combat
    SacrificeTargetAtEndOfCombatEffect,
    /// `GraftAbility`: move one +1/+1 counter from source to target creature
    GraftMoveCounterEffect,
    /// `TransmuteAbility`: search library for a card with same mana value as source, reveal, put into hand, shuffle
    TransmuteEffect,
    /// `DoUnlessTargetPlayerOrTargetsControllerPaysEffect`
    DoUnlessTargetPlayerOrTargetsControllerPaysEffect {
        effects: Vec<EffectDef>,
        #[serde(default)]
        otherwise: Vec<EffectDef>,
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        generic_amount: Option<Amount>,
        #[serde(default)]
        prompt: String,
    },
    /// `PreventNextDamageFromChosenSourceEffect`
    PreventNextDamageFromChosenSourceEffect {
        #[serde(default)]
        to_you: bool,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        only_combat: bool,
        #[serde(default)]
        gain_life: bool,
        #[serde(default)]
        applier: Option<String>,
    },
    /// `MaximumHandSizeControllerEffect` (SET / INCREASE / REDUCE, TargetController, WhileOnBattlefield or UntilYourNextTurn)
    MaximumHandSizeControllerEffect {
        amount: Amount,
        #[serde(default)]
        mod_kind: String,
        #[serde(default)]
        target_controller: String,
        #[serde(default)]
        until_next_turn: bool,
    },
    /// `GoadAllEffect`: goad all matching permanents until your next turn
    GoadAllEffect {
        filter: Filter,
    },
    /// `ReturnToHandSpellEffect`: return the resolving spell from the stack to its owner's hand
    ReturnToHandSpellEffect,
    /// `ShuffleSpellEffect`: shuffle the resolving spell from the stack into its owner's library
    ShuffleSpellEffect,
    /// `CantAttackControllerAttachedEffect`: attached creature can't attack controller (or planeswalkers)
    CantAttackControllerAttachedEffect {
        #[serde(default)]
        or_planeswalker: bool,
    },
    /// `BecomesChosenCreatureTypeSourceEffect`: source becomes a chosen creature type
    BecomesChosenCreatureTypeSourceEffect {
        #[serde(default)]
        non_wall: bool,
        #[serde(default = "default_true")]
        until_eot: bool,
    },
    /// `SkipNextTurnSourceEffect`: controller skips their next `count` turns
    SkipNextTurnSourceEffect {
        #[serde(default = "one_u32")]
        count: u32,
    },
    /// `PlayWithHandRevealedEffect`: players play with hands revealed (visibility only)
    PlayWithHandRevealedEffect {
        #[serde(default)]
        who: String,
    },
    /// `BecomesBasicLandEnchantedEffect`: enchanted land becomes basic land type(s) with intrinsic mana abilities
    BecomesBasicLandEnchantedEffect {
        subtypes: Vec<String>,
    },
    /// `SearchLibraryAndExileTargetEffect`: search target player's library for N cards and exile them
    SearchLibraryAndExileTargetEffect {
        amount: u32,
        #[serde(default)]
        up_to: bool,
    },
    /// `EnterBattlefieldPayCostOrPutGraveyardEffect`: as this enters, pay cost or put into graveyard
    EnterBattlefieldPayCostOrPutGraveyardEffect {
        cost: Vec<CostDef>,
    },
    /// `CastAsThoughItHadFlashAllEffect(Duration.EndOfTurn, filter)`
    CastAsThoughItHadFlashThisTurnEffect {
        filter: Filter,
    },
    /// `DamageEachOtherOpponentThatMuchEffect`: deals stored damage to each opponent other than the target
    DamageEachOtherOpponentThatMuchEffect,
    /// `RemoveFromCombatSourceEffect`: removes the source from combat
    RemoveFromCombatSourceEffect,
    /// `RemoveFromCombatTargetEffect`: removes target creature from combat (`Melee`)
    RemoveFromCombatTargetEffect,
    /// `Stolen Uniform` delayed resolution: if target Equipment is attached to a creature you control, unattach it
    UnattachIfControlledTargetEffect,
    /// `SkipCombatStepEffect`: target player skips their next combat phase
    SkipCombatStepEffect {
        #[serde(default)]
        eot: bool,
    },
    /// `DoUnlessAnyPlayerPaysEffect`: any player may pay to prevent the effects
    DoUnlessAnyPlayerPaysEffect {
        effects: Vec<EffectDef>,
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        generic_amount: Option<Amount>,
        #[serde(default)]
        prompt: String,
    },
    /// `ProvokeRequirementEffect`: target creature must block the source this turn if able
    MustBlockSourceTargetEffect,
    /// `KinshipBaseEffect`: look at top card of library; if it shares a creature type with source, may reveal and run effects
    KinshipEffect {
        effects: Vec<EffectDef>,
    },
    /// `SkipDrawStepEffect`: skip your draw step
    SkipDrawStepEffect,
    /// `GoadAttachedEffect`: attached creature is goaded
    GoadAttachedEffect,
    /// `RegenerateAttachedEffect`: regenerate the attached creature (LKI-aware)
    RegenerateAttachedEffect,
    /// `DestroyAttachedToEffect`: destroy the attached permanent (LKI-aware)
    DestroyAttachedToEffect {
        #[serde(default)]
        no_regen: bool,
    },
    /// `BecomesColorSourceEffect`: source becomes a color (chosen if `None`)
    BecomesColorSourceEffect {
        #[serde(default)]
        color: Option<Color>,
        duration: Duration,
    },
    /// `AssignNoCombatDamageSourceEffect`: source assigns no combat damage
    AssignNoCombatDamageSourceEffect {
        #[serde(default)]
        end_of_combat: bool,
    },
    /// `SoulbondEntersSelfEffect`
    SoulbondEntersSelfEffect,
    /// `SoulbondEntersOtherEffect`
    SoulbondEntersOtherEffect,
    /// `ExileThenReturnTargetEffect(yourControl, …, PutCards)`: the same, under your control (`your_control`) or
    /// tapped
    ExileThenReturnUnderTargetEffect {
        #[serde(default)]
        your_control: bool,
        #[serde(default)]
        tapped: bool,
        /// `PutCards.BATTLEFIELD_TAPPED_ATTACKING`: and attacking (`Combat.addAttackingCreature`, The Neutrinos)
        #[serde(default)]
        attacking: bool,
        /// `withEnterWithCounters(+1/+1 × n)`: each card returns with that many +1/+1 counters
        /// (`game.setEnterWithCounters`, Daydream)
        #[serde(default)]
        p1p1: i32,
    },
    /// `PutCardFromHandOntoBattlefieldEffect(..., true)`: target/active player may put a card of `filter` from hand onto bf
    PutCardFromTargetHandOntoBattlefieldEffect {
        filter: Filter,
    },
    /// spell/ability effect: if a creature dealt damage by source this turn would die, exile it instead
    ExileDealtDamageBySourceThisTurnEffect,
    /// static: cards matching `filter` in your hand have miracle (cost reduced by `reduction`, or fixed cost)
    GainMiracleAllEffect {
        filter: Filter,
        #[serde(default)]
        reduction: u32,
        #[serde(default)]
        fixed_cost: Option<String>,
    },
    /// `PutCardFromHandOntoBattlefieldEffect`: you may (always asked) put a card of `filter` from your hand onto the
    /// battlefield, tapped or attacking
    PutCardFromHandOntoBattlefieldEffect {
        filter: Filter,
        #[serde(default)]
        tapped: bool,
        #[serde(default)]
        attacking: bool,
    },
    /// `MillCardsEachPlayerEffect`: each player of `who` ("any", "opponent"), from you in turn order, mills `amount`
    MillCardsEachPlayerEffect {
        amount: Amount,
        who: String,
    },
    /// `MillHalfLibraryTargetEffect`: the target players mill half their library, rounded down (or up)
    MillHalfLibraryTargetEffect {
        #[serde(default)]
        round_up: bool,
    },
    /// `PutOnTopOrBottomLibraryTargetEffect`: the first target's owner puts it on the top (`n`th from the top) or
    /// the bottom of their library, asked "Top" or "Bottom"
    PutOnTopOrBottomLibraryTargetEffect {
        #[serde(default = "one")]
        n: usize,
    },
    /// `SearchLibraryPutOnLibraryEffect`: search your library for cards of `filter`, shuffle, then put them on top
    SearchLibraryPutOnLibraryEffect {
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
    },
    /// `ExileReturnBattlefieldNextEndStepTargetEffect`: exile the targets; at the beginning of the next end step
    /// return those cards to the battlefield under their owner's (or your) control, tapped or not
    ExileReturnBattlefieldNextEndStepTargetEffect {
        #[serde(default)]
        your_control: bool,
        #[serde(default)]
        tapped: bool,
        #[serde(default)]
        counters: Option<CounterDef>,
    },
    /// the delayed half of `ExileReturnBattlefieldNextEndStepTargetEffect`: its fixed targets, cards still in exile,
    /// return to the battlefield (`ReturnToBattlefieldUnder…ControlTargetEffect`)
    ReturnToBattlefieldTargetEffect {
        #[serde(default)]
        your_control: bool,
        #[serde(default)]
        tapped: bool,
        #[serde(default)]
        counters: Option<CounterDef>,
    },
    /// `ExileAndReturnSourceEffect(PutCards.BATTLEFIELD[_TAPPED])`: exile this permanent, then return it under its
    /// owner's (or your) control
    ExileAndReturnSourceEffect {
        #[serde(default)]
        your_control: bool,
        #[serde(default)]
        tapped: bool,
        /// `PutCards.BATTLEFIELD_TRANSFORMED`: it returns as its back face
        #[serde(default)]
        transformed: bool,
    },
    /// `ShuffleIntoLibraryTargetEffect`: the targets' owners shuffle them into their libraries (asked first when
    /// optional)
    ShuffleIntoLibraryTargetEffect {
        #[serde(default)]
        optional: bool,
    },
    /// `ExileAllEffect`: exile every permanent of the filter
    ExileAllEffect {
        filter: Filter,
    },
    /// `ExileAttachedEffect`: exile the permanent this is attached to
    ExileAttachedEffect,
    /// `UntapAttachedEffect`: untap the permanent this is attached to
    UntapAttachedEffect,
    /// `DrawCardAllEffect`: each player of `who`, from you in turn order, draws `amount`
    DrawCardAllEffect {
        amount: Amount,
        who: String,
    },
    /// `ExileCardYouChooseTargetOpponentEffect`: the target opponent reveals their hand; you choose a card of the
    /// filter from it and exile it
    ExileCardYouChooseTargetOpponentEffect {
        filter: Filter,
    },
    /// `RevealLibraryPutIntoHandEffect`: reveal the top `amount`, put every card of the filter into your hand and
    /// the rest on the bottom of your library (in any order, or a random one) or into your graveyard
    RevealLibraryPutIntoHandEffect {
        amount: Amount,
        filter: Filter,
        #[serde(default)]
        graveyard: bool,
        #[serde(default)]
        any_order: bool,
    },
    /// `ShuffleIntoLibrarySourceEffect`: this object, while it's still the same one, is shuffled into its owner's
    /// library
    ShuffleIntoLibrarySourceEffect,
    /// `ShuffleYourGraveyardIntoLibraryEffect`
    ShuffleYourGraveyardIntoLibraryEffect,
    /// `CreateTokenAllEffect`: each player of `who`, from you in turn order, creates the tokens of `effect` (a
    /// `CreateTokenEffect`)
    CreateTokenAllEffect {
        who: String,
        effect: Box<EffectDef>,
    },
    /// `ExileCardsFromTopOfLibraryControllerEffect(amount[, toUniqueExileZone, faceDown])`: you exile the top `amount`
    /// cards of your library (`unique`: into the source's exile zone, for "the cards exiled with {this}"; `face_down`:
    /// face down)
    ExileCardsFromTopOfLibraryControllerEffect {
        amount: Amount,
        #[serde(default)]
        unique: bool,
        #[serde(default)]
        face_down: bool,
    },
    /// `MayExileCardFromHandPlottedEffect(filter)`: you may exile a card of the filter from your hand; it becomes
    /// plotted
    MayExileCardFromHandPlottedEffect {
        #[serde(default)]
        filter: Filter,
    },
    /// `ExileFaceDownTopNLibraryYouMayPlayAsLongAsExiledTargetEffect(castOnly, manaAdjustment, amount)`: the target
    /// player's top `amount` cards exiled face down; you may play them (only cast them with `cast_only`; with mana of
    /// any type with `any_mana`) for as long as they stay exiled
    ExileFaceDownTopNYouMayPlayEffect {
        amount: Amount,
        #[serde(default)]
        cast_only: bool,
        #[serde(default)]
        any_mana: bool,
    },
    /// `ExileTopCardPlayUntilExileAnotherEffect`: you exile the top card of your library into the source's exile zone;
    /// you may play it until another card is exiled with the source (the others leave that zone)
    ExileTopCardPlayUntilExileAnotherEffect,
    /// `ReturnFromExileForSourceEffect(zone)`: the cards in the source's exile zone (exiled with it, by the permanent
    /// that left in a leaves trigger) go to `zone` ("hand", "battlefield" or "graveyard"), each its owner's
    ReturnFromExileForSourceEffect {
        zone: String,
    },
    /// `ReturnFromGraveyardAtRandomEffect(filter, Zone.HAND|Zone.BATTLEFIELD[, amount])`: return up to `amount`
    /// random matching cards from your graveyard to your hand or the battlefield
    ReturnFromGraveyardAtRandomEffect {
        filter: Filter,
        to: String,
        #[serde(default = "one_i32")]
        amount: i32,
    },
    /// `ExileCardsFromTopOfLibraryTargetEffect`: the target player exiles the top `amount` cards of their library
    ExileCardsFromTopOfLibraryTargetEffect {
        amount: Amount,
    },
    /// `ExileFromZoneTargetEffect(Zone.HAND, filter, amount, false)`: the target player exiles `amount` cards of the
    /// filter from their hand
    ExileFromHandTargetEffect {
        filter: Filter,
        #[serde(default = "one")]
        amount: usize,
    },
    /// `ExileFromZoneTargetEffect(Zone.GRAVEYARD, ...)`: target player exiles cards from their graveyard
    ExileFromGraveTargetEffect {
        #[serde(default)]
        filter: Filter,
        #[serde(default = "one")]
        amount: usize,
        #[serde(default)]
        with_source: bool,
    },
    /// `DealtDamageToCreatureBySourceDies(this, Duration.WhileOnBattlefield)`
    ExileDealtDamageBySourceEffect,
    /// `DiscardHandTargetEffect`: target player discards their hand
    DiscardHandTargetEffect,
    /// `BlocksIfAbleAllEffect`: matching creatures block each combat if able
    BlocksIfAbleAllEffect {
        filter: Filter,
        #[serde(default)]
        duration: Option<Duration>,
    },
    /// `AttackIfAbleTargetRandomOpponentSourceEffect`
    AttackIfAbleTargetRandomOpponentSourceEffect,
    /// `SetCardColorAttachedEffect`: attached permanent is set to these colors
    SetCardColorAttachedEffect {
        colors: Vec<Color>,
    },
    /// `SetCardSubtypeAttachedEffect`: attached creature loses creature types and becomes these subtypes
    SetCardSubtypeAttachedEffect {
        subtypes: Vec<String>,
    },
    /// `ActivateAbilitiesAnyTimeYouCouldCastInstantEffect`
    ActivateAbilitiesAnyTimeYouCouldCastInstantEffect {
        ability_class: String,
    },
    /// `SweepEffect`: return any number of lands of `subtype` you control to hand and store count
    SweepEffect {
        subtype: String,
    },
    /// `BecomeBlockedTargetEffect`: marks target attacking creatures as blocked
    BecomeBlockedTargetEffect,
    /// `BecomesChosenCreatureTypeTargetEffect`: target creature becomes a chosen creature type
    BecomesChosenCreatureTypeTargetEffect {
        #[serde(default)]
        non_wall: bool,
        #[serde(default)]
        until_eot: bool,
    },
    /// `CanBlockAsThoughtItHadShadowEffect`: this creature can block creatures with shadow
    CanBlockAsThoughtItHadShadowEffect,
    /// `EachSpellYouCastHasReplicateEffect`: each matching spell you cast has replicate
    EachSpellYouCastHasReplicateEffect {
        filter: Filter,
        #[serde(default)]
        fixed_cost: Option<String>,
    },
    /// `EpicEffect`: for the rest of the game you can't cast spells; at each of your upkeeps copy this spell without epic
    EpicEffect,
    /// internal upkeep delayed effect created by `EpicEffect`
    EpicCopyEffect {
        card: u32,
        zcc: u32,
    },
    /// rebound's upkeep trigger: its owner may cast the exiled card without paying its mana cost
    ReboundCastSpellFromExileEffect,
    /// paradigm's first main phase trigger: cast a copy of the exiled card without paying its mana cost
    ParadigmCastCopyEffect {
        card: u32,
        zcc: u32,
    },
    /// returns the targets to their owners' hands
    ReturnToHandTargetEffect,
    /// return this to its owner's hand: from the battlefield, or (unless `battlefield_only`) the graveyard or exile
    /// it went to (Rancor)
    ReturnToHandSourceEffect {
        #[serde(default)]
        battlefield_only: bool,
    },
    /// returns the attachment granting this ability to its owner's hand (`TrustyBoomerangEffect`,
    /// `RazorBoomerangEffect`)
    ReturnAttachedToHandEffect,
    TapTargetEffect,
    UntapTargetEffect,
    /// taps the source
    TapSourceEffect,
    /// `MeldEffect`: if you both own and control the source (attacking, when `attacking`) and a permanent named
    /// `with` (`this` is the source's card), exile them, then meld them into `into`, a card of its own (`MeldCard`)
    /// that enters with the two cards as its halves (tapped and attacking, when `attacking`)
    MeldEffect {
        with: String,
        into: Box<CardJson>,
        #[serde(default)]
        attacking: bool,
        this: String,
    },
    /// the first target's permanents phase out (702.26), with what's attached to them
    PhaseOutTargetEffect,
    /// the source phases out, if it's still the same permanent
    PhaseOutSourceEffect,
    /// counters the target spell unless its controller pays `cost`
    CounterUnlessPaysEffect {
        #[serde(default)]
        cost: Vec<CostDef>,
        /// `{X}`, worked out as it resolves, instead of a fixed cost
        #[serde(default)]
        generic: Option<Amount>,
        /// exiled instead of put into the graveyard
        #[serde(default)]
        exile: bool,
        /// `withIfTheyDo`: done when its controller pays (Don't Make a Sound's surveil 2)
        #[serde(default)]
        if_they_do: Vec<EffectDef>,
    },
    /// the controller draws `draw` cards, then discards `discard` (asked first when optional)
    DrawDiscardControllerEffect {
        draw: i32,
        discard: i32,
        #[serde(default)]
        optional: bool,
    },
    /// the controller discards `amount` cards (`random`: at random, Curse-Marred Demon)
    DiscardControllerEffect {
        amount: Amount,
        #[serde(default)]
        random: bool,
    },
    /// the target player reveals their hand and you choose a card of the filter; they discard it (Duress)
    DiscardCardYouChooseTargetEffect {
        filter: Filter,
        /// reveals only this many cards of their choice instead of their hand (`DiscardCardYouChooseTargetEffect(
        /// DynamicValue)`: Acquisitions Expert's party size)
        #[serde(default)]
        reveal: Option<Amount>,
        /// "you may choose" (`setOptional(true)`: Extract the Truth): the choice may be nothing
        #[serde(default)]
        optional: bool,
    },
    /// exile the target until the source leaves the battlefield (Banishing Light)
    ExileUntilSourceLeavesEffect,
    /// the source explores `amount` times (`ExploreSourceEffect`)
    ExploreSourceEffect {
        amount: Amount,
    },
    /// the target creature explores
    ExploreTargetEffect,
    /// the target creature can't be blocked this turn
    CantBeBlockedTargetEffect {
        duration: Duration,
    },
    /// an Aura spell's effect: it's attached to its target as it enters
    AttachEffect,
    /// a static ability's effect: the permanent this is attached to gets +power/+toughness
    #[serde(alias = "BoostEquippedEffect")]
    BoostEnchantedEffect {
        power: Amount,
        toughness: Amount,
    },
    /// a static ability's effect: the permanent this is attached to can't attack or block
    CantAttackBlockAttachedEffect,
    /// "cards in graveyards can't be the targets of spells or abilities" (a static's
    /// `CantBeTargetedCardsGraveyardsEffect`, read by `possible_targets`)
    CantBeTargetedCardsGraveyardsEffect,
    /// "{this} can't be sacrificed" (`CantBeSacrificedSourceEffect`)
    CantBeSacrificedSourceEffect,
    /// "enchanted/equipped creature can't be the target of <filter>" (`CantBeTargetedAttachedEffect`)
    CantBeTargetedAttachedEffect {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        opponents_only: bool,
    },
    /// "enchanted creature can't attack" (a static's `CantAttackAttachedEffect`: a restriction, not an ability, so a
    /// "loses all abilities" leaves it: Retro-Mutation)
    CantAttackAttachedEffect,
    /// each player (of `who`) discards `amount` cards they choose, all at once
    DiscardEachPlayerEffect {
        amount: Amount,
        who: String,
    },
    /// exile the target player's graveyard
    ExileGraveyardAllTargetPlayerEffect,
    /// exile the target player's graveyard into the source's exile zone (`ExileGraveyardAllTargetPlayerEffect(true)`)
    ExileGraveyardAllTargetPlayerForSourceEffect,
    /// exile all cards from all graveyards
    ExileGraveyardAllPlayersEffect,
    /// exile the target into this permanent's exile zone (Skyclave Apparition)
    ExileTargetForSourceEffect,
    /// the owner of the cards this exiled creates an X/X `token`, X their total mana value
    CreateXXTokenExiledEffect {
        token: TokenDef,
    },
    /// look at the target opponent's hand; you may exile a nonland card from it, which its owner may play for {2} more
    EliteSpellbinderEffect,
    /// the target opponent reveals their hand; you choose a card of the filter from it, exiled until this leaves
    KitesailFreebooterExileEffect {
        filter: Filter,
    },
    /// put this card from your hand onto the battlefield tapped and attacking (ninjutsu)
    NinjutsuEffect,
    /// the controller takes an extra turn after this one (and loses at that turn's end step if `lose_at_end`)
    AddExtraTurnControllerEffect {
        #[serde(default)]
        lose_at_end: bool,
        #[serde(default)]
        applier: Option<String>,
    },
    /// the spell is exiled as it resolves, instead of going to the graveyard
    ExileSpellEffect,
    /// demonstrate: copy this spell for yourself, then choose an opponent to also copy it (`DemonstrateAbility`)
    DemonstrateEffect,
    /// enchanted/equipped permanent has protection from the color chosen for this attachment
    /// (`ProtectionChosenColorAttachedEffect`)
    ProtectionChosenColorAttachedEffect {
        #[serde(default)]
        not_remove_itself: bool,
        #[serde(default)]
        not_remove_controlled: bool,
    },
    /// exile `{this}` with time counters on it (`ExileSpellWithTimeCountersEffect`; XMage always puts 3 time counters)
    ExileSpellWithTimeCountersEffect {
        #[serde(default)]
        gains_suspend: bool,
    },
    /// `RepairAbility`: put `amount` repair counters on `{this}` in your graveyard when it dies
    AddRepairCountersEffect {
        amount: i32,
    },
    /// `RepairAbility`: remove a repair counter at your upkeep while in graveyard; fire `RepairLastCounter` when 0 left
    RepairRemoveCounterEffect,
    /// `RepairAbility`: allow casting `{this}` from your graveyard until end of turn
    RepairCastFromGraveyardEffect,
    /// static continuous effect adding `subtypes` to permanents matching `filter` (`BecomesSubtypeAllEffect`, `loseOther = false`)
    BecomesSubtypeAllEffect {
        subtypes: Vec<String>,
        filter: Filter,
    },
    /// venture into the dungeon: enter the first room of a dungeon you choose, or advance to the next room
    /// (`VentureIntoTheDungeonEffect`, `Game.ventureIntoDungeon`)
    VentureIntoTheDungeonEffect,
    /// return the source to the battlefield; it's an enchantment, not a creature, from then on
    EnduringGlimmerReturnEffect,
    /// remove up to `amount` counters, of any kinds, from the target (Glissa Sunslayer)
    RemoveUpToAmountCountersEffect {
        amount: i32,
    },
    /// Fabled Passage: search your library for a card of the filter, shuffle, put it onto the battlefield tapped,
    /// then untap it if you control four or more lands
    FabledPassageSearchForLandEffect {
        filter: Filter,
    },
    /// its second half, done by the first
    FabledPassageUntapLandEffect,
    /// Scavenging Ooze: exile the target card from a graveyard; if it was a creature card, put a +1/+1 counter on
    /// this and you gain 1 life
    ScavengingOozeEffect,
    /// Koth, the Geomancer: 1 damage to each opponent; if the land that entered is a Mountain, add {R}
    KothTheGeomancerEffect,
    /// a static ability's effect: the turn this entered, its loyalty abilities can be activated at instant speed
    TheWanderingEmperorEffect,
    /// a static ability's effect: your Lizards, Mice, Otters and Raccoons deal 1 more damage
    ValleyFlamecallerEffect,
    /// a static ability's effect: noncombat damage your sources would deal to an opponent's creature is that many
    /// -1/-1 counters instead
    SoulScarMageDamageReplacementEffect,
    /// Kalastria Highborn: you gain 2 life, then the target player loses 2 life
    LoseGainEffect,
    /// Magmatic Hellkite: destroy the target land; its controller searches their library for a basic land card, puts
    /// it onto the battlefield tapped with a stun counter, then shuffles
    MagmaticHellkiteEffect,
    /// Floodpits Drowner: shuffle this and the target creature into their owners' libraries
    FloodpitsDrownerEffect,
    /// "choose a color": the permanents of `filter` gain protection from it until end of turn
    GainProtectionFromColorAllEffect {
        filter: Filter,
    },
    /// Elven Passage: search for a basic land, shuffle, put it onto the battlefield tapped; may behold an Elf to untap it
    ElvenPassageEffect,
    /// the controller gains life equal to the toughness of the permanent whose entering triggered the ability
    RighteousValkyrieEffect,
    /// `first` damage to the first target, then `second` damage to the second
    DamageTargetAndTargetEffect {
        first: i32,
        second: i32,
    },
    /// `AddCardSubTypeTargetEffect`: the target permanents gain a subtype until end of turn, or for as long as each
    /// stays (`Duration.Custom`)
    AddCardSubTypeTargetEffect {
        subtype: String,
        duration: Duration,
    },
    /// `AddCreatureTypeAdditionEffect`: the ability's first target (a creature card it just returned) is a `subtype`,
    /// and black with `black`, in addition to its other types and colors, for as long as it stays
    AddCreatureTypeAdditionEffect {
        subtype: String,
        #[serde(default)]
        black: bool,
    },
    /// the source gains card types (until end of turn): a crewed Vehicle becomes an artifact creature
    AddCardTypeSourceEffect {
        types: Vec<CardType>,
        duration: Duration,
    },
    /// layer 7b, worked out each time it's read (Java's `DynamicValue` in `apply`): the source's (or, `target`, the
    /// target's) base power and/or toughness. Resolving, until end of turn (`EndOfTurn`) or for as long as it's
    /// that object (`WhileOnBattlefield`, Java's `EndOfGame`); in a static ability, while its source is there.
    /// `SetBasePowerSourceEffect(n, duration)`, `SetBasePowerToughnessSourceEffect(value, duration)`,
    /// `SetBasePowerToughnessTargetEffect(power, null, duration)`, `SetBaseToughnessSourceEffect`
    SetBasePtEffect {
        #[serde(default)]
        power: Option<Amount>,
        #[serde(default)]
        toughness: Option<Amount>,
        #[serde(default)]
        target: bool,
        duration: Duration,
    },
    /// a characteristic-defining ability: the source's base power is a number (Lumbering Worldwagon)
    SetBasePowerSourceEffect {
        amount: Amount,
    },
    /// a characteristic-defining ability: the source's base toughness is a number (Traproot Kami)
    SetBaseToughnessSourceEffect {
        amount: Amount,
    },
    /// `BoostAllOfChosenSubtypeEffect`: all creatures of the source's chosen creature type get +p/+t
    BoostAllOfChosenSubtypeEffect {
        power: Amount,
        toughness: Amount,
        #[serde(default)]
        exclude_source: bool,
    },
    /// `BecomesCreatureAttachedWithActivatedAbilityOrSpellEffect`: the enchanted permanent becomes a creature (Genju)
    BecomesCreatureAttachedWithActivatedAbilityOrSpellEffect {
        token: TokenDef,
        duration: Duration,
    },
    /// `ConditionalContinuousEffect(BoostTargetEffect(p, t, Duration.Custom), SourceTappedCondition.TAPPED)`
    BoostTargetWhileSourceTappedEffect {
        power: Amount,
        toughness: Amount,
    },
    /// `DoUnlessControllerPaysEffect`: the controller may pay `cost`; otherwise `effect` runs
    DoUnlessControllerPaysEffect {
        effect: Box<EffectDef>,
        cost: CostDef,
    },
    /// a static ability's effect: a card or token that would be put into a graveyard from anywhere is exiled
    /// instead (Rest in Peace); `only_you`: only a card (or token) you own, into your graveyard (Hades, Sorcerer of
    /// Eld); `cards_only`: not a token; `duration` "EndOfTurn": resolving, for the rest of the turn (Forgotten Cellar)
    GraveyardFromAnywhereExileReplacementEffect {
        #[serde(default)]
        only_you: bool,
        #[serde(default)]
        cards_only: bool,
        #[serde(default)]
        duration: Option<String>,
    },
    /// an opponent's card that would be put into a graveyard from anywhere is exiled instead
    LeylineOfTheVoidEffect,
    /// Valgavoth: a card you didn't control going to an opponent's graveyard is exiled with it instead
    ValgavothTerrorEaterReplacementEffect,
    /// Valgavoth: during your turn, the cards exiled with it may be played, spells for life
    ValgavothTerrorEaterPlayEffect,
    /// pay `cost` any number of times; when you do, that many +1/+1 counters on the source, then exile up to that
    /// many instants and sorceries (mana value 3 or less) from your graveyard and cast copies free
    BloodthirstyAdversaryEffect {
        cost: String,
    },
    /// the reflexive part: exile the target cards, then you may cast a copy of each without paying its mana cost
    BloodthirstyAdversaryCopyEffect,
    /// cipher (`CipherEffect`): you may exile the resolving spell card encoded on a creature you control, which
    /// gains "whenever this creature deals combat damage to a player, you may cast a copy of that card"
    CipherEffect,
    /// that ability's effect (`CipherStoreEffect`): cast a copy of the encoded card (`card`, its object number)
    /// without paying its mana cost, the copy without cipher
    CipherStoreEffect {
        card: u32,
    },
    /// exile the target card, copy it, and cast the copy (if you choose to, when `optional`), without paying its mana
    /// cost when `no_mana` (`ExileTargetCardCopyAndCastEffect`)
    ExileTargetCardCopyAndCastEffect {
        no_mana: bool,
        optional: bool,
    },
    /// counter the target ability; its artifact, creature or planeswalker loses all abilities while the source stays
    TishanasTidebinderEffect,
    /// the target opponent reveals their hand; you exile a nonland card from it, yours to cast if the gift was promised
    CruelclawsHeistEffect,
    /// you may have the target creature gain reach until end of turn
    AcademicDisputeEffect,
    /// learn, with no cards outside the game: you may "wish" (for nothing), or else discard a card to draw one
    LearnEffect,
    /// exile the target spell; it becomes plotted (its owner may cast it free as a sorcery on a later turn)
    AvenInterrupterEffect,
    /// each other Angel you control enters with an additional +1/+1 counter for each Angel you already control
    GiadaFontOfHopeEntersBattlefieldEffect,
    /// a static ability's effect: each land is also the basic land type, with its mana ability (Urborg)
    AddBasicLandTypeAllLandsEffect {
        subtype: String,
    },
    /// a static ability's effect: each permanent the filter matches also has the subtype (Laughing Jasper Flint)
    AddCardSubtypeAllEffect {
        filter: Filter,
        subtype: String,
    },
    /// exile the top X cards of the target opponent's library (X: outlaws you control); you may cast spells from
    /// among them this turn, spending mana as though it were any type
    LaughingJasperFlintEffect,
    /// exile the top card of that player's library; you may cast it this turn
    RagavanNimblePilfererEffect,
    /// the defending player reveals the top card of their library; a land card goes to their hand
    GoblinGuideEffect,
    /// 1 damage to the first target (a player or planeswalker) and to the second (a creature that player controls);
    /// 3 each if a land entered under your control this turn (landfall)
    SearingBlazeEffect,
    /// your opponents can't cast noncreature spells this turn
    RangerCaptainOfEosEffect,
    /// the target land becomes an Island (losing its other land types and abilities) for as long as the source
    /// remains on the battlefield
    TideShaperEffect,
    /// target permanent(s) become basic land type(s) (`BecomesBasicLandTargetEffect`)
    BecomesBasicLandTargetEffect {
        duration: LandBecomesDuration,
        #[serde(default)]
        choose_land_type: bool,
        #[serde(default = "yes")]
        lose_other: bool,
        #[serde(default)]
        land_types: Vec<String>,
    },
    /// you may put a creature card with mana value equal to the source's charge counters from your hand onto the
    /// battlefield
    AetherVialEffect,
    /// counter the target spell; it's exiled instead of put into its owner's graveyard
    CounterTargetExileEffect,
    /// the targets lose all abilities until end of turn (`LoseAllAbilitiesTargetEffect(Duration.EndOfTurn)`)
    LoseAllAbilitiesTargetEffect,
    /// a static ability's effect: the source doesn't untap during its controller's untap step
    DontUntapInControllersUntapStepSourceEffect,
    /// untap the source
    UntapSourceEffect,
    /// a regeneration shield on each target
    RegenerateTargetEffect,
    /// remove a time counter from the suspended source card; the last one sets off its `SuspendLastCounter` trigger
    SuspendRemoveTimeCounterEffect,
    /// its owner may cast the suspended source card without paying its mana cost; if they don't, it stays exiled
    SuspendPlayCardEffect,
    /// Unholy Annex: each opponent loses 2 life and you gain 2 life
    UnholyAnnexDrainEffect,
    /// the source becomes prepared: a copy of its prepare spell in exile, which its controller may cast
    BecomePreparedSourceEffect,
    /// if this spell was cast from a graveyard: exiled, then onto the battlefield transformed with a finality counter
    EsperOriginsEffect,
    /// reveal the top card of your library; a permanent card goes to your hand
    SummonEsperMaduinEffect,
    /// `ChooseACardNameEffect(LAND_NAME)`: the source's chosen name
    ChooseLandNameEffect,
    /// a static ability's effect: activated abilities of sources with the chosen name can't be activated unless
    /// they're mana abilities (Petrified Hamlet)
    PetrifiedHamletCostEffect,
    /// a static ability's effect: the spell costs {1} less for each permanent sacrificed for its `SacrificeXTargetCost`
    RottenmouthViperCostReductionEffect,
    /// for each blight counter on the source, each opponent loses 4 life unless they sacrifice a nonland permanent
    /// or discard a card
    RottenmouthViperEffect,
    /// Old-Growth Troll: it returns as an Aura enchanting a Forest you control, which has "{T}: Add {G}{G}" and
    /// "{1}, {T}, sacrifice this land: create a tapped `token`"
    OldGrowthTrollReturnEffect {
        token: serde_json::Value,
    },
    /// the target player mills `amount` cards
    MillCardsTargetEffect {
        amount: Amount,
    },
    /// the target becomes the token's kind of creature, its types and subtypes replaced, with its abilities too
    BecomesCreatureTargetEffect {
        token: TokenDef,
        duration: Duration,
        /// "loses all abilities and becomes …" (Turn to Frog)
        #[serde(default)]
        lose_abilities: bool,
        /// "it's still a land": every prior type and subtype stays (205.1b)
        #[serde(default)]
        still_land: bool,
        /// "named …" (`loseName`, layer 3)
        #[serde(default)]
        named: Option<String>,
    },
    /// all permanents matching `filter` become the token's kind of creature (`BecomesCreatureAllEffect`)
    BecomesCreatureAllEffect {
        token: TokenDef,
        filter: Filter,
        duration: Duration,
        #[serde(default)]
        lose_color: bool,
        #[serde(default)]
        keep_prior: bool,
        #[serde(default)]
        lose_types: bool,
        #[serde(default)]
        lose_name: bool,
    },
    /// if this isn't a creature, it becomes the token's kind of creature for good; still a land
    GreatHallOfTheBiblioplexEffect {
        token: TokenDef,
    },
    /// the source becomes the token's kind of creature (still its old types with `retain`), with its abilities too
    BecomesCreatureSourceEffect {
        token: TokenDef,
        #[serde(default)]
        retain: bool,
        duration: Duration,
    },
    /// `BecomesCreatureSourceEffect(...).withDynamicPT(power, toughness)`: locks in dynamic P/T at resolution
    BecomesCreatureSourceDynamicPtEffect {
        token: TokenDef,
        #[serde(default)]
        retain: bool,
        duration: Duration,
        power: Amount,
        toughness: Amount,
    },
    /// `AbilitiesCostReductionControllerEffect`: reduces generic activation cost of matching abilities you activate
    AbilitiesCostReductionControllerEffect {
        filter: String,
        #[serde(default = "one_u32")]
        amount: u32,
    },
    /// `RestrictionUntapNotMoreThanEffect`: during their untap step, affected players can't untap more than `amount`
    /// permanents matching `filter` (Static Orb, Winter Orb, Winter Moon, Smoke, Stoic Angel, Damping Field,
    /// Imi Statue, Mungha Wurm, Dovin Baan's emblem)
    RestrictionUntapNotMoreThanEffect {
        amount: usize,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        who: String,
        #[serde(default)]
        source_untapped: bool,
    },
    /// `PayCostToAttackBlockEffectImpl` / `CantAttackBlockUnlessPaysSourceEffect` / `CantAttackYouUnlessPayAllEffect`:
    /// attack and/or block tax with mana, dynamic mana, or non-mana cost
    PayCostToAttackBlockEffect {
        #[serde(default)]
        attack: bool,
        #[serde(default)]
        block: bool,
        scope: String,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        cost: String,
        #[serde(default)]
        generic: Option<Amount>,
        #[serde(default)]
        attacker_counters: bool,
        #[serde(default)]
        non_mana_cost: Option<Box<CostDef>>,
        #[serde(default)]
        attacker_min_power: Option<i32>,
        #[serde(default)]
        until_eot: bool,
        #[serde(default)]
        prompt: String,
    },
    /// `AsThoughEffectType.BLOCK_LANDWALK` / `BLOCK_PLAINSWALK` / `BLOCK_ISLANDWALK` / `BLOCK_SWAMPWALK` /
    /// `BLOCK_MOUNTAINWALK` / `BLOCK_FORESTWALK`: creatures (or enchanted creature if `attached`) can block creatures
    /// with the matching landwalk (`land`: `"any"` or basic land subtype) as though they didn't have it
    BlockLandwalkEffect {
        land: String,
        #[serde(default)]
        attached: bool,
    },
    /// spells matching `filter` (any controller's) can't be countered (`Gaea's Herald`, `Leyline of Lifeforce`,
    /// `Root Sliver`)
    CantBeCounteredFilterAllEffect {
        filter: Filter,
    },
    /// spells and abilities your opponents control can't cause you to sacrifice permanents (`Sigarda, Host of Herons`,
    /// `Tajuru Preserver`)
    CantSacrificeOpponentsSourcesEffect,
    /// attached permanent can't be sacrificed (`Assault Suit`)
    CantBeSacrificedAttachedEffect,
    /// mill four; you may put a permanent card from among them into your hand; then a Food if you control a
    /// Squirrel or returned one
    CacheGrabEffect {
        token: TokenDef,
    },
    /// return a creature card you choose from your graveyard to the battlefield with a finality counter
    ScavengersTalentEffect,
    /// put the target card from a graveyard onto the battlefield under your control
    ReturnFromGraveyardToBattlefieldTargetEffect {
        #[serde(default)]
        tapped: bool,
        /// under its owner's control (`ReturnToBattlefieldUnderOwnerControlTargetEffect`)
        #[serde(default)]
        owner: bool,
        /// also returns exiled cards (`ReturnToBattlefieldUnderOwnerControlTargetEffect` after exiling)
        #[serde(default)]
        from_exile: bool,
        /// enter transformed on its back face (`withTransformed(true)`)
        #[serde(default)]
        transformed: bool,
        /// it enters with these counters (`…WithCounterTargetEffect`)
        #[serde(default)]
        counters: Option<CounterDef>,
        /// and attacking (`ReturnFromGraveyardToBattlefieldTargetEffect(tapped, true)`: Alesha)
        #[serde(default)]
        attacking: bool,
    },
    /// the target player discards `amount` cards of their choice (`random`: at random)
    DiscardTargetEffect {
        amount: Amount,
        #[serde(default)]
        random: bool,
    },
    /// the speed designation's trigger: increase your speed by 1, up to 4 (`SpeedEffect`)
    IncreaseSpeedEffect,
    /// you get an emblem (abilities in the command zone), read like a token class
    GetEmblemEffect {
        emblem: TokenDef,
    },
    /// the target player gets an emblem (`GetEmblemTargetPlayerEffect`: Ob Nixilis Reignited's −8)
    GetEmblemTargetPlayerEffect {
        emblem: TokenDef,
    },
    /// a Career timed twist resolving (`CareerTimedTwists.TwistEffect`): its message, its edge and its life. Made by
    /// the host (`crate::career::twists_emblem`), never read from a card
    CareerTwistEffect {
        #[serde(skip)]
        twist: Arc<crate::career::Twist>,
    },
    /// a Career mode emblem or delayed objective effect (Horde flip, Archenemy scheme, Puzzle/Trial objective, THG)
    CareerModeEffect {
        #[serde(skip)]
        action: Arc<crate::career::ModeAction>,
    },
    /// the target player sacrifices `amount` permanents of the filter
    SacrificeEffect {
        filter: Filter,
        amount: Amount,
    },
    /// each opponent sacrifices `amount` permanents of the filter (all chosen, then sacrificed together)
    SacrificeOpponentsEffect {
        filter: Filter,
        amount: Amount,
    },
    /// each player sacrifices `amount` permanents of the filter (all chosen, then sacrificed together)
    SacrificeAllEffect {
        filter: Filter,
        amount: Amount,
    },
    /// each opponent chooses a permanent they control of each permanent type and sacrifices the rest
    LilianaDreadhordeGeneralEffect,
    /// the target card in your graveyard gains flashback until end of turn, for its mana cost
    GainFlashbackTargetEffect,
    /// +1/+1 counters on the targets, as many on each as was divided to it
    DistributeCountersEffect,
    /// -1/-1 counters, divided as the targets were chosen (Splendid Agony)
    DistributeM1M1CountersEffect,
    /// -2/-1 counters, divided as the targets were chosen (Contagion)
    DistributeM2M1CountersEffect,
    /// distributed counters that are removed at end of turn (`DistributeCountersEffect(...).withRemoveAtEndOfTurn()`)
    DistributeCountersRemoveAtEotEffect {
        counter: String,
    },
    /// damage divided as the targets were chosen (`DamageMultiEffect`)
    DamageMultiEffect,
    /// each nonland permanent you control is all colors
    LeylineOfTheGuildpactEffect,
    /// until end of turn, the source becomes an X/X green Hydra creature, still a land
    LairOfTheHydraEffect,
    /// lands you control are every basic land type
    BecomesAllBasicsControlledEffect,
    /// a static's rules text only (`InfoEffect`)
    InfoEffect,
    /// equip's effect: the source is attached to the target creature
    EquipEffect,
    /// an Aura's static: what it enchants is also the token's kind of creature, with its base power and toughness
    BecomesCreatureAttachedEffect {
        token: TokenDef,
        /// what it loses (`BecomesCreatureAttachedEffect.LoseType`: ALL, ABILITIES, COLOR, SUBTYPE…); none: nothing
        #[serde(default)]
        lose: Option<String>,
        /// "… named Legitimate Businessperson" (layer 3: Witness Protection)
        #[serde(default)]
        named: Option<String>,
    },
    /// a Siege defeated: exile it, then cast it transformed without paying its mana cost
    SiegeDefeatedEffect,
    /// a static: this can't attack or block unless the condition holds
    /// this attacks each combat if able (`AttacksIfAbleSourceEffect`, `AttacksEachCombatStaticAbility`), while the
    /// condition holds (`ConditionalRequirementEffect`)
    AttacksIfAbleSourceEffect {
        #[serde(default)]
        condition: Option<Condition>,
    },
    CantAttackBlockUnlessConditionSourceEffect {
        condition: Condition,
    },
    /// this can't be blocked by creatures of the filter (granted for the duration)
    CantBeBlockedByCreaturesSourceEffect {
        filter: Filter,
        duration: Duration,
    },
    /// 2 damage to the creature that entered; if it was a Dinosaur dealt damage, the source gets +2/+0 this turn
    MaraudingRaptorEffect,
    /// as this enters: tapped, and its controller chooses a color (its chosen-color mana abilities make that color),
    /// other than `except` when there is one (the Thriving lands' "choose a color other than red")
    EntersTappedChooseColorEffect {
        #[serde(default)]
        except: Option<String>,
    },
    /// `ChooseColorEffect` as this enters: its controller chooses a color (other than `except` when set)
    ChooseColorEffect {
        #[serde(default)]
        except: Option<String>,
    },
    /// a Case's "to solve": the source permanent becomes solved
    SolveEffect,
    /// creature cards in your graveyard may be cast from there until end of turn
    CaseOfTheUneatenFeastEffect,
    /// `MayCastTargetCardEffect` (one use): asked "Cast X?", then the target card is cast now, its costs paid (with
    /// mana of any type when `any_mana`)
    MayCastTargetCardEffect {
        #[serde(default)]
        any_mana: bool,
        /// without paying its mana cost (`CastManaAdjustment.WITHOUT_PAYING_MANA_COST`)
        #[serde(default)]
        free: bool,
        /// if that card would be put into your graveyard this turn, exile it instead
        #[serde(default)]
        then_exile: bool,
    },
    /// creatures with power less than this one's can't block it
    CantBeBlockedByCreaturesWithLessPowerEffect,
    /// damage from your sources to an opponent or a permanent of theirs is doubled
    TwinflameTyrantEffect,
    /// the controller mills `amount` cards
    MillCardsControllerEffect {
        amount: Amount,
    },
    /// manifest (or cloak) the top cards of your library: each onto the battlefield face down, a 2/2 creature
    /// (`ManifestEffect`)
    ManifestEffect {
        amount: Amount,
        #[serde(default)]
        cloak: bool,
    },
    /// manifest dread: look at the top two cards, manifest one, the other into your graveyard; then these counters
    /// on it (`ManifestDreadEffect`)
    ManifestDreadEffect {
        #[serde(default)]
        counters: Vec<CounterDef>,
    },
    /// a static effect on a spell: it can't be countered
    CantBeCounteredSourceEffect,
    /// a static effect of a card in its owner's hand: "if a spell or ability an opponent controls causes you to discard
    /// this card, put it onto the battlefield instead of putting it into your graveyard" (`DiscardOntoBattlefieldEffect`,
    /// read by `rules::discard_card`)
    DiscardOntoBattlefieldEffect,
    /// `SearchLibraryPutIn…Effect`: the controller (or the target's controller) searches their library for cards of
    /// the filter, puts them `to`, then shuffles; asked first when optional (always, for the target's controller)
    SearchLibraryEffect {
        filter: Filter,
        #[serde(default = "one")]
        min: usize,
        #[serde(default = "one")]
        max: usize,
        to: PutCards,
        #[serde(default)]
        optional: bool,
        #[serde(default)]
        target_controller: bool,
    },
    /// the source deals `amount` damage to its controller
    DamageControllerEffect {
        amount: Amount,
    },
    /// `DamageAttachedControllerEffect`: source deals `amount` damage to the controller of what it is attached to
    DamageAttachedControllerEffect {
        amount: Amount,
    },
    /// `CantBeCopiedSourceEffect`: this spell on the stack can't be copied
    CantBeCopiedSourceEffect,
    /// the target players draw `amount` cards (optionally, when `optional` is true)
    DrawCardTargetEffect {
        amount: Amount,
        #[serde(default)]
        optional: bool,
    },
    /// the controller scries `amount`
    ScryEffect {
        amount: Amount,
    },
    /// the controller surveils `amount`
    /// static: nonland permanent cards in graveyards and libraries can't enter the battlefield
    WeatheredRunestoneEffect,
    /// static: players can't cast spells from graveyards or libraries
    WeatheredRunestoneEffect2,
    /// as this enters, choose a permanent of the filter (not targeted)
    ChooseCreatureEffect {
        filter: Filter,
    },
    /// the creature chosen as the source entered gains the ability until end of turn
    ChosenCreatureGainsAbilityEffect {
        ability: Box<AbilityDef>,
    },
    /// evolve's +1/+1 counter, if the creature that entered still has greater power or toughness
    EvolveEffect,
    /// a regeneration shield on the source until end of turn
    RegenerateSourceEffect,
    /// regenerate {this}; when it regenerates this way, fire a reflexive trigger (`RegenerateSourceWithReflexiveEffect`)
    RegenerateSourceWithReflexiveEffect {
        effects: Vec<EffectDef>,
        #[serde(default)]
        copy_targets: bool,
        #[serde(default)]
        rule: String,
    },
    /// Greasefang: the target Vehicle card returns with haste, back to hand at the next end step
    GreasefangOkibaBossEffect,
    /// pay `cost` any number of times, then `effects` with X the times paid (a reflexive trigger with that rule)
    DoIfAnyNumberCostPaid {
        cost: Vec<CostDef>,
        effects: Vec<EffectDef>,
        #[serde(default)]
        reflexive: Option<String>,
    },
    /// the source (and/or the target's permanents: `target`, without `source`) gains the chosen one of `abilities`
    /// (named by `names`, their rule texts) until end of turn
    GainsChoiceOfAbilitiesEffect {
        abilities: Vec<AbilityDef>,
        names: Vec<String>,
        #[serde(default = "yes")]
        source: bool,
        #[serde(default)]
        target: bool,
        #[serde(default)]
        until_your_next_upkeep: bool,
    },
    /// creates one token with power and toughness `amount` (`new SharkToken(xValue)`)
    CreateXXTokenEffect {
        token: TokenDef,
        amount: Amount,
    },
    /// the source gets +X/+0 until end of turn (X: creature cards in your graveyard), then may fight the target
    KraulHarpoonerEffect,
    /// surveil 1; a card put into the graveyard with mana value up to the life you gained this turn goes to your hand
    EnlightenedConfidantEffect,
    SurveilEffect {
        amount: Amount,
    },
    /// looks at the top `look` cards (or `look_count` of them), puts up to (or exactly) `pick` of `filter` where
    /// `picked` says and the rest where `looked` says; `optional` asks first
    LookLibraryAndPickControllerEffect {
        #[serde(default)]
        look: i32,
        #[serde(default)]
        look_count: Option<String>,
        /// any other `DynamicValue` for the number looked at (Nessian Game Warden)
        #[serde(default)]
        look_amount: Option<Amount>,
        pick: i32,
        #[serde(default)]
        filter: Filter,
        picked: PutCards,
        looked: PutCards,
        #[serde(default)]
        up_to: bool,
        #[serde(default)]
        optional: bool,
        /// pick up to the X paid in place of `pick` (Kayla's Reconstruction)
        #[serde(default)]
        pick_x: bool,

        /// "if you didn't put a card … this way, …" (`withOtherwiseEffect`: Adventure Awaits)
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        otherwise: Vec<EffectDef>,
        /// `RevealLibraryPickControllerEffect`: reveal all looked cards (and do not re-reveal picked cards)
        #[serde(default)]
        reveal_all: bool,
    },
    /// a static ability's effect: the permanents of `filter` have `ability`
    /// a static ability's effect: the permanent this Aura enchants has the ability
    GainAbilityAttachedEffect {
        ability: Box<AbilityDef>,
        #[serde(default)]
        doesnt_remove_itself: bool,
    },
    /// a Role token attached to each target (`CreateRoleAttachedTargetEffect`)
    CreateRoleAttachedTargetEffect {
        token: TokenDef,
    },
    GainAbilityAllEffect {
        ability: Box<AbilityDef>,
        duration: Duration,
        filter: Filter,
        #[serde(default)]
        exclude_source: bool,
    },
    /// A card's own effect class, read from its `apply` body (`rust/tools/custom_effects.py`): its statements'
    /// effects in order. The sequence names what the body's locals named in slots: "target" (the first target),
    /// "target.controller" (its controller as the outermost sequence began), "you", "source", "second" (the second
    /// target), and the ones it binds (`bind`, `each`). In order: `bind` a slot; stop unless each of `require`
    /// holds (a null check); work out `x`, the X its effects see; then for each of `each` (or once), its effects,
    /// or `otherwise` when `when` (the slot matches the filter) or `may` (its player says yes) doesn't hold. `to`:
    /// the slot its effects' first target is (the effects inherit the sequence's targets otherwise).
    Effects {
        effects: Vec<EffectDef>,
        #[serde(default)]
        otherwise: Vec<EffectDef>,
        #[serde(default)]
        bind: Option<Box<Bind>>,
        #[serde(default)]
        require: Vec<Require>,
        #[serde(default)]
        x: Option<Quantity>,
        #[serde(default)]
        to: Option<String>,
        #[serde(default)]
        each: Option<Each>,
        #[serde(default)]
        when: Option<When>,
        #[serde(default)]
        may: Option<May>,
    },
    /// destroys the target permanent; it can't be regenerated (`DestroyTargetEffect(true)`)
    DestroyNoRegenerateTargetEffect,
    /// the source fights the target creature (`FightTargetSourceEffect`): both must be creatures
    FightTargetSourceEffect,
    /// `controller.moveCards(card, zone, source, game)`: the target cards to a zone ("HAND", "EXILED", "GRAVEYARD",
    /// "BATTLEFIELD" or "BATTLEFIELD_TAPPED" under the controller's control, "LIBRARY_BOTTOM")
    MoveTargetCardsEffect {
        zone: String,
    },
    /// the target cards (a pile, pointed with `to`) together to a zone, as `player.moveCards(cards, zone, …)`,
    /// `putCardsOnTopOfLibrary` and `putCardsOnBottomOfLibrary` (in any order, or a random one) do
    PutTargetCardsEffect {
        put: PutCards,
    },
    /// `player.revealCards(source, cards, game)`: the target cards are shown to everyone while the object resolves
    RevealTargetCardsEffect,
    /// `player.lookAtCards(source, cards, game)`: the target cards are shown to the controller
    LookAtTargetCardsEffect,
    /// `pile.addAll(slot)` / `pile.add(card)`: a sequence's pile gets the slot's objects (in an `Effects`
    /// sequence only)
    PileAddEffect {
        pile: String,
        slot: String,
    },
    /// `pile.removeAll(slot)` / `pile.remove(card)`
    PileRemoveEffect {
        pile: String,
        slot: String,
    },
    /// `pile.retainZone(zone, game)`: only the pile's cards now in that zone ("LIBRARY", "HAND", "GRAVEYARD",
    /// "EXILED", "BATTLEFIELD") stay in it
    PileRetainZoneEffect {
        pile: String,
        zone: String,
    },
    /// `controller.shuffleLibrary(source, game)`
    ShuffleLibrarySourceEffect,
    /// `new ShuffleLibrarySourceEffect(true)`: "you may shuffle" (Ponder)
    ShuffleLibrarySourceOptionalEffect,
    /// its controller sacrifices each target permanent (`SacrificeTargetEffect`, `permanent.sacrifice(source, game)`)
    SacrificeTargetEffect,
    /// the target player shuffles their library (`ShuffleLibraryTargetEffect`)
    ShuffleLibraryTargetEffect,
    /// static (layer 4): nonbasic lands are Mountains (Blood Moon)
    NonbasicLandsAreMountainsEffect,
    /// `PartnersWithSearchEffect`: target player may search their library for `name`, put it into hand, shuffle
    PartnerWithSearchEffect {
        name: String,
    },
    /// `MyriadEffect`: in multiplayer, creates tapped-and-attacking copies for each other opponent (no-op in 1v1)
    MyriadEffect,
    /// `EchoEffect`: sacrifice source unless controller pays `cost`
    EchoEffect {
        cost: CostDef,
    },
    /// `CumulativeUpkeepEffect`: the controller may pay `cost` once for each age counter on the source (a mana
    /// or life cost); if they don't, they sacrifice it
    CumulativeUpkeepEffect {
        cost: CostDef,
    },
    /// `BecomesColorTargetEffect`: target permanent or spell becomes `color` (or chosen color if None)
    BecomesColorTargetEffect {
        #[serde(default)]
        color: Option<Color>,
        #[serde(default)]
        colorless: bool,
        #[serde(default)]
        retain: bool,
        duration: Duration,
    },
    /// `GoadTargetEffect`: target creature is goaded until your next turn (must attack each combat if able)
    GoadTargetEffect,
    /// `BloodLust`: +4/-4 if target creature's toughness is 5 or greater, otherwise +4/-(toughness - 1) until EOT
    BloodLustEffect,
    /// `SearchLibraryPutInHandEffect(new TargetCardAndOrCardInLibrary(type1, type2), reveal)` (Invent)
    SearchLibraryAndOrPutInHandEffect {
        type1: CardType,
        type2: CardType,
        #[serde(default = "yes")]
        reveal: bool,
    },
    /// `SearchLibraryPutInPlayEffect(new TargetCardInLibrarySharingLandType(0, max), true)` (Myriad Landscape)
    SearchBasicLandsSharingTypeTappedEffect {
        #[serde(default = "one")]
        max: usize,
    },
    /// `BloodTributeLoseLifeEffect`: target opponent loses half their life rounded up, recorded for gain-life follow-up
    BloodTributeLoseLifeEffect,
    /// `BloodTributeGainLifeEffect`: controller gains life equal to the life lost by `BloodTributeLoseLifeEffect`
    BloodTributeGainLifeEffect,
    /// `ThievingSkydiverEffect`: if the first target is an Equipment on the battlefield, attach it to source
    AttachTargetEquipmentToSourceEffect,
    /// `LongRestEffect`: return target cards from your graveyard to hand; if 8+ returned, life becomes 20
    LongRestEffect,
    /// `OrcusPrinceOfUndeathBoostEffect`: each other creature gets -X/-X until EOT, controller loses X life
    OrcusBoostEffect,
    /// `AnimateDeadTriggeredAbility` (Animate Dead, Dance of the Dead, Necromancy)
    AnimateDeadEtbEffect {
        #[serde(default)]
        becomes_aura: bool,
        #[serde(default)]
        tapped: bool,
    },
    /// `DanceOfTheDeadDoIfCostPaidEffect`: enchanted creature's controller may pay {1}{B} to untap it
    DanceOfTheDeadUpkeepEffect,
    /// `SerumPowderReplaceEffect`: mulligan replacement static (no-op post-mulligan)
    SerumPowderReplaceEffect,
    /// `TorrentOfLavaGainAbilityEffect`: while on stack, creatures have `{T}: prevent 1 damage from this spell`
    TorrentOfLavaStaticEffect,
    /// `TorrentOfLavaPreventionEffect`: prevent the next `amount` damage dealt to `{this}` by `(from_id, from_zcc)` this turn
    PreventNextDamageFromSourceToSourceEffect {
        from_id: u32,
        from_zcc: u32,
        amount: i32,
    },
    /// `UrzaPlaneswalkerEffect`: activate loyalty abilities of this permanent twice each turn
    LoyaltyAbilitiesTwiceSourceEffect,
    /// `VoltageSurgeEffect`: deal 2 damage to target, or 4 if additional sacrifice cost was paid
    VoltageSurgeEffect,
    /// `TheEleventhHour` chapter III: `CreateTokenCopyTargetEffect` then rename created tokens to `name`
    CreateTokenCopyNamedTargetEffect {
        base: Box<EffectDef>,
        name: String,
    },
    /// `AddCountersSourceEffect(counter, null, true)` (`putOnCard = true`, All Hallow's Eve): put counters on source in any zone
    AddCountersSourceCardEffect {
        counter: CounterDef,
    },
    /// `AssignNoCombatDamageTargetEffect`: target creature assigns no combat damage this turn/combat (`Laccolith Rig`)
    AssignNoCombatDamageTargetEffect {
        #[serde(default)]
        end_of_combat: bool,
    },
    /// `GainControlAllEffect(Duration.WhileControlled, filter)` (`The Wretched`)
    GainControlAllWhileControlledEffect {
        filter: Filter,
    },
    /// `BecomesCreatureTypeTargetEffect(Duration.EndOfGame, SubType.X)` (`Gornog, the Red Reaper`): permanently replace creature subtypes
    BecomesCreatureTypeTargetEffect {
        subtype: String,
    },
    /// `HideawayPlayEffect(true)` (`Evercoat Ursine`): play up to one card from source's linked exile zone without paying its mana cost
    HideawayPlayOneEffect,
    /// `FortifyAbility`: attach this fortification to target land you control (`Darksteel Garrison`)
    FortifyAttachEffect,
    /// `CastFromHandWithoutPayingManaCostEffect(..., Duration.EndOfTurn)` (`Chandra, Flame's Catalyst`)
    CastFromHandFreeThisTurnEffect {
        filter: Filter,
        #[serde(default = "yes")]
        from_hand: bool,
    },
    /// `AuraSwapAbility`: exchange this Aura with an Aura card in your hand (`Arcanum Wings`)
    AuraSwapEffect,
    /// `SkipUpkeepStepEffect` (`Eon Hub`): players skip their upkeep steps
    SkipUpkeepStepEffect,
    /// `SkipDrawStepThisTurn` (`Elfhame Sanctuary`): skip your draw step this turn
    SkipDrawStepThisTurnEffect,
    /// `CantBeEquippedSourceEffect` (`Goblin Brawler`): this creature can't be equipped
    CantBeEquippedSourceEffect,
    /// `CanAttackAsThoughItHadHasteEnchantedEffect` (`Instill Energy`): enchanted creature can attack as though it had haste
    CanAttackAsThoughItHadHasteEnchantedEffect,
    /// `BlockTappedEffect` (`Masako the Humorless`): tapped creatures you control can block as though they were untapped
    BlockTappedEffect,
    /// `CantAttackIfAttackedLastTurnEffect` (`Giant Turtle`): this creature can't attack if it attacked during your last turn
    CantAttackIfAttackedLastTurnEffect,
    /// `CantAttackIfAttackedLastTurnAllEffect` (`Halls of Mist`): creatures that attacked during their controller's last turn can't attack
    CantAttackIfAttackedLastTurnAllEffect,
    /// `DontUntapIfAttackedLastTurnSourceEffect` (`Goblin Rock Sled`): doesn't untap during your untap step if it attacked during your last turn
    DontUntapIfAttackedLastTurnSourceEffect,
    /// `DontUntapIfAttackedLastTurnEnchantedEffect` (`Tangle Kelp`): enchanted creature doesn't untap during its controller's untap step if it attacked during their last turn
    DontUntapIfAttackedLastTurnEnchantedEffect,
    /// `SearchLibraryDistinctSubtypesPutInHandEffect` (`Yasharn`, `Gem of Becoming`, `Shard Convergence`, `Corpse Harvester`, `Gaea's Balance`)
    SearchLibraryDistinctSubtypesPutInHandEffect {
        subtypes: Vec<String>,
        #[serde(default)]
        basic_only: bool,
        #[serde(default = "yes")]
        reveal: bool,
        #[serde(default)]
        to_battlefield: bool,
    },
    /// `EchoCircletEffect`: equipped/attached creature can block `amount` additional creatures each combat
    CanBlockAdditionalCreatureAttachedEffect {
        amount: i32,
    },
    /// `MeltingEffect`: matching permanents on battlefield lose `supertype`
    RemoveSupertypeAllEffect {
        filter: Filter,
        supertype: String,
    },
    /// `AeveProgenitorOozeNonLegendaryEffect`: source permanent loses `supertype` as long as it's a token
    RemoveSupertypeSourceIfTokenEffect {
        supertype: String,
    },
    /// `RootpathPurifierEffect`: lands you control and land cards in your library are basic
    LandsAndLibraryLandsBasicEffect,
    /// `GibberingDescentSkipUpkeepEffect`: skip your upkeep step if `condition` holds
    SkipUpkeepControllerEffect {
        condition: Condition,
    },
    /// `HotPursuit`: target creature is goaded as long as source remains on battlefield
    GoadTargetUntilSourceLeavesEffect,
    /// `BubblingMuck` / `HighTide` / `PyreRhymer`: until EOT, whenever a permanent of `subtype` is tapped for mana,
    /// add 1 mana of `color` (any player unless `only_you`)
    CreateDelayedManaTriggerEffect {
        subtype: String,
        color: String,
        #[serde(default)]
        only_you: bool,
    },
    /// `ConsecrateLandRuleEffect` / `AntiMagicAuraRuleEffect`: attached permanent can't be enchanted by other Auras
    CantBeEnchantedByOtherAurasAttachedEffect,
    /// `UnableToScreamPreventingEffect`: attached face-down permanent can't be turned face up
    CantTurnFaceUpAttachedEffect,
    /// `SpatialBindingReplacementEffect`: target permanent can't phase out until your next upkeep
    CantPhaseOutTargetUntilYourNextUpkeepEffect,
    /// `ThickSkinnedGoblinCostModificationEffect`: you may pay {0} rather than pay echo costs for permanents you control
    PayZeroEchoEffect,
    /// `SongcrafterMageEffect`: target card in your graveyard gains harmonize until EOT for its mana cost
    GainHarmonizeTargetEffect,
    /// `FrenziedSaddlebruteEffect`: all creatures can attack your opponents and their planeswalkers as though they had haste
    CanAttackOpponentsAsThoughHasteEffect,
    /// `FalseCure`: target player loses twice X life
    LoseLifeTargetDoubleXEffect,
    /// `EntanglingTrap`: if X > 0 (you won the clash), target permanent doesn't untap during controller's next untap step
    DontUntapTargetIfXEffect,
    /// `EssenceBottleEffect`: controller gains twice X life
    GainLifeDoubleXEffect,
    /// `SageOfHoursEffect`: controller takes floor(X / 5) extra turns after this one
    ExtraTurnsPerFiveXEffect,
    /// `BruvacTheGrandiloquentReplacementEffect`: if an opponent would mill N cards, they mill 2*N instead
    DoubleOpponentMillEffect,
    /// `EligethCrossroadsAugurReplacementEffect`: if you would scry N cards, draw N cards instead
    ScryInsteadDrawEffect,
    /// `TopographyTrackerEffect`: if a creature you control would explore, it explores twice instead
    ExploreTwiceEffect,
    /// `LethalThrowdownEffect`: draw a card if `OrCost` branch `branch` was paid
    DrawIfOrCostBranchEffect {
        branch: usize,
    },
    /// `AeonEngineEffect`: reverse the game's turn order
    ReverseTurnOrderEffect,
    /// `GoblinTraprunner`: flip `flips` coins and create a token for each flip you win
    CreateTokenFlipCoinsEffect {
        token: TokenDef,
        flips: u32,
        #[serde(default)]
        tapped_and_attacking: bool,
    },
    /// `TheNinthDoctorEffect` / `ObekaSplitterOfSecondsEffect`: take `amount` additional upkeep steps
    ExtraUpkeepStepEffect {
        amount: Amount,
        #[serde(default)]
        after_phase: bool,
    },
    /// `KembasLegionEffect`: source can block an additional creature each combat for each Equipment attached to it
    CanBlockAdditionalCreaturePerEquipmentSourceEffect,
    /// `AetherWebEffect`: enchanted/attached creature can block creatures with shadow as though they didn't have shadow
    CanBlockAsThoughtItHadShadowAttachedEffect,
    /// `TheWaterCrystalEffect`: if an opponent would mill one or more cards, they mill that many plus `plus` instead
    AddOpponentMillEffect {
        plus: u32,
    },
    /// `KarlovWatchdogEffect`: permanents your opponents control can't be turned face up during your turn
    CantTurnFaceUpOpponentsYourTurnEffect,
    /// `MagebaneArmorPreventionEffect`: prevent all noncombat damage that would be dealt to attached creature
    PreventNoncombatDamageAttachedEffect,
    /// `ConfluxTarget`: search your library for up to one card of each listed color, reveal and put into hand
    SearchLibraryDistinctColorsPutInHandEffect {
        colors: Vec<Color>,
        #[serde(default = "yes")]
        reveal: bool,
    },
    /// `SerrasEmissaryEffect`: you and creatures you control have protection from the chosen card type
    ProtectionFromChosenCardTypeControllerAndCreaturesEffect,
    /// `BloodSunEffect`: all lands lose all abilities except mana abilities
    LandsLoseNonManaAbilitiesEffect,
    /// `FastingReplacementEffect`: if you would begin your draw step, you may skip that step instead and gain 2 life
    FastingReplacementEffect,
    /// `CantGainLifeAllEffect(Duration.WhileOnBattlefield, TargetController.ENCHANTED)`: enchanted player can't gain life
    CantGainLifeEnchantedEffect,
    /// `LoseHalfLifeTargetEffect`: target player loses half their life, rounded up
    LoseHalfLifeTargetEffect,
    /// `CloudhoofKirinEffect`: target player mills cards equal to the cast spell's mana value
    MillTargetCastSpellMvEffect,
    /// `LethalExploitEffect`: target creature gets -2/-2 plus -1/-1 per modified creature controlled when cast, until EOT
    LethalExploitEffect,
    /// `VengefulAncestorEffect`: the attacking creature deals `amount` damage to its controller
    AttackerDealsDamageToControllerEffect {
        amount: i32,
    },
    /// `IzzetGeneratoriumReplacementEffect`: if you would get one or more {E}, get that many plus one instead
    AddEnergyPlusOneEffect,
    /// `StrongTheBrutishThespianHealEffect`: you gain life rather than lose life from radiation
    RadiationGainLifeEffect,
    /// `FearOfSleepParalysisEffect`: stun counters can't be removed from permanents your opponents control
    CantRemoveStunCountersOpponentsEffect,
    /// `BrothersYamazakiIgnoreLegendRuleEffectEffect`: if there are exactly two permanents named `name`, legend rule doesn't apply
    IgnoreLegendRuleIfExactlyTwoEffect {
        name: String,
    },
    /// `CanBlockOnlySpaceflightEffect`: source can block only creatures with spaceflight
    CanBlockOnlySpaceflightEffect,
    /// `SeekerOfSlaaneshForceAttackEffect` / `TroveOfTemptationForceAttackEffect`: opponents must attack with at least one creature if able
    OpponentsMustAttackWithAtLeastOneEffect {
        #[serde(default)]
        attack_controller: bool,
    },
    /// `OrcishConscriptsAttackEffect`: source can't attack unless at least `min_others` other creatures attack
    CantAttackUnlessOthersEffect {
        min_others: usize,
    },
    /// `OrcishConscriptsBlockEffect`: source can't block unless at least `min_others` other creatures block
    CantBlockUnlessOthersEffect {
        min_others: usize,
    },
    /// `StrengthTestingHammerEffect`: roll a `sides`-sided die; equipped creature gets +result/+0 until EOT
    RollDieBoostEquippedEffect {
        sides: i32,
    },
    /// `HullbreacherReplacementEffect`: opponent's extra card draw replaced with creating a Treasure token
    HullbreacherReplacementEffect {
        token: TokenDef,
    },
    /// `AlmsCollectorReplacementEffect`: if opponent would draw 2+ cards, you and they each draw 1 instead
    AlmsCollectorReplacementEffect,
    /// `DestroySourceEffect`: destroy source permanent if still on battlefield with matching zcc
    DestroySourceEffect,
    /// `TargetPlayerGainControlSourceEffect` (`Coveted Jewel`): target player permanently gains control of source
    TargetPlayerGainControlSourceEffect,
    /// `BloodletterEffect`: sacrifice source; if you do, it deals `amount` damage to each creature and each player
    SacrificeSourceThenDamageAllEffect {
        amount: i32,
    },
    /// `EllieBrickMasterEffect`: active player creates a tapped `token` attacking target opponent
    ActivePlayerCreatesTokenAttackingTargetEffect {
        token: TokenDef,
    },
    /// `ChecksAndBalancesEffect`: each opponent of target spell's controller may discard a card; if all do, counter it
    ChecksAndBalancesEffect,
    /// `SyrixCarrierOfTheFlameCastEffect`: you may cast source from your graveyard
    MayCastSourceFromGraveyardEffect,
    /// `AvengeEffect`: destroy all creatures; you gain 1 life for each creature destroyed this way
    DestroyAllCreaturesGainLifeEffect,
    /// `ElbrusTheBindingBladeEffect`: unattach source permanent
    UnattachSourceEffect,
    /// `PriorityBoardingEffect`: reveal top card of library; if MV < X, may exile and play it this turn
    PriorityBoardingEffect,
    /// `RoccoStreetChefEffect`: each player exiles top card of library and may play it until your next end step
    RoccoStreetChefEffect,
    /// `LaquatussChampion` / `SoulScourge`: target player loses `amount` life (player remembered on source)
    LoseLifeTargetAndRememberEffect {
        amount: i32,
    },
    /// `LaquatussChampion` / `SoulScourge`: remembered target player gains `amount` life
    GainLifeLinkedPlayerEffect {
        amount: i32,
    },
    /// `SpiritualFocusDrawCardEffect`: controller may draw `amount` cards
    MayDrawCardEffect {
        amount: i32,
    },
    /// `WidespreadPanicEffect`: target player puts a card from their hand on top of their library
    PutCardFromHandOnTopTargetPlayerEffect,
    /// `PsychicSurgeryEffect`: look at top 2 cards of target player's library, may exile 1, put rest on top in any order
    PsychicSurgeryEffect,
    /// `GloriousPurposeEffect`: exile top `count` cards of library, may cast any number free, put rest into hand
    ExileTopMayCastFreeRestHandEffect {
        count: usize,
    },
    /// `PerchProtectionEffect`: if gift promised, phase out controlled permanents, life total can't change and protection from everything until next turn
    PerchProtectionEffect,
    /// `FleshwritherEffect`: search library for a creature card with the same mana value as source, put onto battlefield, shuffle
    SearchLibrarySameMvToBattlefieldEffect,
    /// `DelifsConeLifeEffect`: controller gains life equal to target creature's power
    GainLifeTargetPowerEffect,
    /// `PhantasmalSphereEffect`: target opponent creates an X/X blue Orb creature token with flying where X = +1/+1 counters on source
    PhantasmalSphereEffect {
        token: TokenDef,
    },
    /// `RavenousWampaEffect`: controller gains life equal to source's `sacrificed_toughness`
    GainLifeSacrificedToughnessEffect,
    /// `CosmiumCatalystEffect`: choose a random exiled card used to craft source and may cast it free
    CosmiumCatalystEffect,
    /// `CarthTheLionLoyaltyCostEffect`: planeswalkers' loyalty abilities you activate cost an additional +1
    CarthTheLionLoyaltyCostEffect,
    /// `BloodfeatherPhoenixEffect`: return source from graveyard to battlefield with haste until end of turn
    BloodfeatherPhoenixEffect,
    /// `DeadIronSledgeDestroyEffect`: destroy both the equipped creature and the blocking/blocked creature
    DeadIronSledgeDestroyEffect,
    /// `InfiniteAuthorityEffect`: destroy target creature; if destroyed, delayed next end step +1/+1 counter on enchanted creature
    InfiniteAuthorityEffect,
    /// `LilianasTalentEffect`: put all creature cards from all graveyards onto the battlefield under your control
    PutAllGraveyardCreaturesUnderYourControlEffect,
    /// `DivineInterventionDrawEffect`: the game is a draw
    GameIsDrawEffect,
    /// `RegenerationsRestoredEffect`: exile source; when you do, reflexive trigger to take an extra turn
    RegenerationsRestoredEffect,
    /// `ParadoxHazeEffect`: target player gets an additional upkeep step after this step
    ExtraUpkeepTargetPlayerEffect,
    /// `GrandMoffTarkinEffect`: destroy target creature unless its controller pays 2 life; if paid, draw a card
    GrandMoffTarkinEffect,
    /// `RendmawCreakingNestEffect`: each player creates a tapped token that is goaded for the rest of the game
    RendmawEffect {
        token: TokenDef,
    },
    /// `BreenaTheDemagogueEffect`: if attacked opponent still has more life than another opponent, target player draws 1 and you put two +1/+1 counters on a creature you control
    BreenaTheDemagogueEffect,
    /// `GhostArkEffect`: each artifact creature card currently in your graveyard gains unearth {3} until end of turn
    GhostArkEffect,
    /// `FroghemothEffect`: exile target graveyard cards, +1/+1 counter per creature, gain 1 life per noncreature
    FroghemothEffect,
    /// `GarrukApexPredatorEffect3`: controller gains life equal to target creature's LKI toughness
    GainLifeTargetLkiToughnessEffect,
    /// `HibernationsEndEffect`: search library for a creature card with mana value equal to age counters on source, put onto BF, shuffle
    HibernationsEndEffect,
    /// `ThoughtLashExileLibraryEffect`: controller exiles all cards from their library
    ExileLibraryControllerEffect,
    /// `NukaNukeLauncherDelayedTriggeredAbility`: until end of target defending player's next turn, they get 2 rad counters whenever they cast a spell
    NukaNukeLauncherDelayedEffect,
    /// `Kinetic Ooze`: double `name` counters on all legal targets in the second target group
    DoubleCountersSecondTargetEffect {
        name: String,
    },
    /// `JaceRealitySculptorExileLibrariesEffect`: exile all but the bottom card of each opponent's library
    ExileAllButBottomOpponentsLibrariesEffect,
    /// `Volcano Hellion`: echo {X} where X is your life total
    EchoControllerLifeEffect,
    /// `VolcanoHellionEffect`: choose an amount of damage; deal that much unpreventable damage to you and target creature
    VolcanoHellionEffect,
    /// `ForagingWickermawManaEffect`: source becomes the color of mana just produced until end of turn
    BecomesAnyColorMadeEotEffect,
    /// `GraywatersFixerEffect` / `SliverGravemotherEffect` / `WireSurgeonsEffect`: matching cards in your graveyard have encore
    GrantEncoreInGraveyardEffect {
        filter: Filter,
        #[serde(default)]
        generic_mv: bool,
    },
    /// `CurseClothWrappingsEffect`: target creature card in your graveyard gains embalm equal to its mana cost until EOT
    GrantEmbalmTargetEotEffect,
    /// `FealtyToTheRealmEffect`: the monarch controls enchanted creature
    MonarchControlsEnchantedEffect,
    /// `AutumnWillowEffect`: until EOT, target player may target source as though it didn't have shroud
    IgnoreShroudTargetPlayerEotEffect,
    /// `KindredDenialEffect`: counter target spell and seek a card with the same mana value
    KindredDenialEffect,
    /// `ObsessiveCollectorEffect`: seek a card with mana value equal to the number of cards in your hand
    ObsessiveCollectorEffect,
    /// `ConjurersBanEffect`: until your next turn, spells with the chosen name can't be cast and lands with it can't be played
    ConjurersBanEffect,
    /// `BallotBrokerReplacementEffect` / `BragosRepresentativeReplacementEffect`: extra vote while voting
    ExtraVoteEffect {
        #[serde(default)]
        optional: bool,
    },
    /// `KrarksThumbEffect`: flip an extra coin and ignore one when you would flip a coin
    KrarksThumbEffect,
    /// `GigantoplasmCopyApplier`: permanently sets source's base power and toughness to X/X while on BF
    SetBasePtXSourcePermanentEffect,
    /// `CrystallineResonance`: become a copy of target permanent until your next turn, keeping source's own abilities
    CrystallineResonanceCopyEffect,
    /// `MirkwoodTrapperEffect`: target attacking player chooses an attacking creature; it gets +2/+0 until EOT
    MirkwoodTrapperEffect,
    /// `RinoaAngelWingEffect`: choose up to one died card from batch, return tapped under owner's control with a flying counter
    RinoaAngelWingEffect,
    /// `SunglassesOfUrzaManaAsThoughtEffect`: you may spend white mana as though it were red mana
    SpendWhiteAsRedEffect,
    /// `StromgaldSpyEffect`: reveal target player's hand while source remains on the battlefield
    StromgaldSpyEffect,
    /// `DeathMatchEffect`: entering creature's controller may give target creature -3/-3 until end of turn
    DeathMatchEffect,
    /// `PandemoniumEffect`: entering creature deals damage equal to its power to target
    PandemoniumEffect,
    /// `ShieldmageAdvocateEffect`: prevent all damage to second target this turn by a source of your choice
    PreventAllFromChosenSourceToSecondTargetEffect,
    /// `PowerSurgeDamageEffect`: deal damage equal to untapped lands active player controlled at beginning of turn
    PowerSurgeDamageEffect,
    /// `MindstormCrownEffect`: draw a card if active player had 0 cards in hand at beginning of turn, else deal 1 to you
    MindstormCrownEffect,
    /// `HuntingWildsEffect`: untap Forests put onto battlefield by SearchLibraryEffect and animate as 3/3 green haste lands
    HuntingWildsKickedEffect,
    /// `UndiscoveredParadiseEffect`: return `{this}` to owner's hand during your next untap step
    ReturnSourceAtNextUntapEffect,
    /// `TheFallenEffect`: `{this}` deals 1 damage to each opponent it has dealt damage to this game
    TheFallenEffect,
    /// `ShahOfNaarIsleEffect`: each opponent may draw up to `max` cards
    EachOpponentMayDrawUpToEffect {
        max: i32,
    },
    /// `MusicianEffect`: target creature gains upkeep pay {1} per music counter or destroy if it doesn't already have it
    MusicianGrantUpkeepEffect,
    /// `MusicianTriggeredAbility` upkeep body: destroy `{this}` unless controller pays `{1}` per music counter on `{this}`
    MusicianUpkeepEffect,
    /// `ArcumsWeathervane`: target permanent gains or loses a supertype (`add: true/false`) permanently
    ChangeSupertypeTargetEffect {
        supertype: String,
        add: bool,
    },
    /// `TomikOrzhovLawmageEffect`: no more than one creature can attack this planeswalker each combat
    MaxOneAttackerPlaneswalkerEffect,
    /// `TomikDistinguishedAdvokistTargetEffect`: lands on battlefield and in graveyards can't be targeted by opponents
    LandsCantBeTargetedByOpponentsEffect,
    /// `TomikDistinguishedAdvokistRestrictionEffect`: opponents can't play land cards from graveyards
    OpponentsCantPlayLandsFromGraveyardEffect,
    /// `LiquidFireEffect`: deal X damage to target creature and 5 - X damage to that creature's controller
    LiquidFireEffect,
    /// `SearchLibraryPutInHandOrOnBattlefieldEffect`: search library for `filter`; if named `named`, put onto battlefield, else hand
    SearchLibraryHandOrNamedToBattlefieldEffect {
        filter: Filter,
        #[serde(default = "yes")]
        reveal: bool,
        named: String,
    },
    /// `GainAllCreatureTypesTargetEffect(Duration.Custom)` (`Oko, Lorwyn Liege`)
    GainAllCreatureTypesTargetPermanentEffect,
    /// `OkoShadowmoorScionEffect`: choose a creature type; create Oko emblem giving +3/+3, vigilance, hexproof
    OkoShadowmoorScionEffect,
    /// `MaularTheNextEvolutionEffect`: double target creature's power and toughness until end of turn
    DoublePowerToughnessTargetEffect,
    /// `CoinOfMasteryEffect`: creatures you control enter with +1/+1 counters equal to artifact mana spent to cast them
    CoinOfMasteryEffect,
    /// `SpecterOfMortalityEffect`: each other creature gets -X/-X until end of turn where X is `item.cost_exiled.len()`
    SpecterOfMortalityEffect,
    /// `AmzuSwarmsHungerEffect`: create token and put `item.x` counters of `counter` on it
    CreateTokenWithTriggerXCountersEffect {
        token: TokenDef,
        counter: String,
    },
    /// `ErtaisFamiliarReplacementEffect`: until your next upkeep, `{this}` can't phase out
    CantPhaseOutSourceUntilYourNextUpkeepEffect,
    /// `FreyalisesWindsReplacementEffect`: permanent with wind counter removes all wind counters instead of untapping in untap step
    FreyalisesWindsEffect,
    /// `BewitchingLeechcraftReplacementEffect`: if this creature would untap in untap step, remove a +1/+1 counter instead; if you do, untap it
    BewitchingLeechcraftEffect,
    /// `TimeVaultReplacementEffect`: if you would begin your turn while `{this}` is tapped, you may skip that turn to untap `{this}`
    TimeVaultEffect,
    /// `TapestryWardenEffect`: creatures you control with toughness > power station permanents using toughness
    StationByToughnessEffect,
    /// `MoxDiamondReplacementEffect`: as `{this}` enters, discard a land card or put `{this}` into owner's graveyard
    MoxDiamondEffect,
    /// `ChampionsOfMinasTirithEffect`: target opponent may pay `{X}` (X = cards in their hand); if they don't, they can't attack you this combat
    ChampionsOfMinasTirithEffect,
    /// `NissaStewardOfElementsEffect`: look at top card of library; if land or creature with MV <= loyalty on `{this}`, may put onto battlefield
    NissaStewardOfElementsEffect,
    /// `JaredCarthalionTrueHeirMonarchEffect`: you can't become the monarch this turn
    CantBecomeMonarchThisTurnEffect,
    /// `JaredCarthalionTrueHeirPreventionEffect`: if damage would be dealt to `{this}` while you're monarch, prevent it and put that many +1/+1 counters on `{this}`
    PreventDamageToSourcePutCountersWhileMonarchEffect,
    /// `CorneredMarketReplacementEffect`: players can't cast spells or play nonbasic lands with same name as a nontoken permanent
    CorneredMarketEffect,
    /// `CrowdControlWardenReplacementEffect`: as `{this}` enters or is turned face up, put `amount` counters of `counter` on it
    EntersOrTurnedFaceUpWithCountersEffect {
        counter: String,
        amount: Amount,
    },
    /// `MeliraSylvokOutcastEffect`: you can't get poison counters
    CantGetPoisonCountersControllerEffect,
    /// `CantHaveCountersAllEffect`: matching permanents can't have `counter` counters put on them (empty = any counter)
    CantHaveCountersAllEffect {
        filter: Filter,
        #[serde(default)]
        counter: String,
    },
    /// `MeliraSylvokOutcastEffect3`: matching permanents lose `ability` (static)
    LoseAbilityAllStaticEffect {
        ability: Box<AbilityDef>,
        filter: Filter,
    },
    /// `YurlokOfScorchThrashRuleEffect`: a player losing unspent mana loses that much life
    ManaBurnEffect,
    /// `DesolationEffect`: each player who tapped a land for mana this turn sacrifices a land; deal 2 to each who sacrificed a Plains
    DesolationEffect,
    /// `OkkAttackEffect`: `{this}` can't attack unless a creature with greater power also attacks
    CantAttackUnlessGreaterPowerAttacksEffect,
    /// `OkkBlockEffect`: `{this}` can't block unless a creature with greater power also blocks
    CantBlockUnlessGreaterPowerBlocksEffect,
    /// `CloakOfConfusionEffect`: attached creature assigns no combat damage this turn
    AssignNoCombatDamageAttachedEffect,
    /// `ShimmerwildsGrowthColorEffect`: enchanted permanent is the color chosen for `{this}`
    SetChosenColorAttachedEffect,
    /// `TamiyoCollectorOfTalesRuleEffect`: spells and abilities your opponents control can't cause you to discard cards or sacrifice permanents
    CantDiscardOrSacrificeOpponentsSourcesEffect,
    /// `TamiyoCollectorOfTalesEffect`: choose nonland card name, reveal top 4, put chosen-name cards into hand and rest into graveyard
    TamiyoCollectorOfTalesEffect,
    /// `VeyranVoiceOfDualityEffect`: casting/copying instant or sorcery doubles triggers of permanents you control
    VeyranAdditionalTriggersEffect,
    /// `FelixFiveBootsEffect`: creature you control dealing combat damage to a player doubles triggers of permanents you control
    FelixFiveBootsAdditionalTriggersEffect,
    /// `KrangTheAllPowerfulEffect`: player drawing a card doubles triggers of permanents you control
    KrangAdditionalTriggersEffect,
    /// `TwinningStaffEffect`: copying a spell copies it an additional time
    TwinningStaffEffect,
    /// `GuardianBeastConditionalEffect`: while untapped, noncreature artifacts you control can't be enchanted or change control
    GuardianBeastEffect,
    /// `CantBeBlockedUnlessAllEffect` (`Tromokratis`): can't be blocked unless all creatures defending player controls block it
    CantBeBlockedUnlessAllEffect,
    /// `HeartOfBogardanEffect`: deal `2 * item.x - 2` damage to target player/pw's controller and each creature they control
    HeartOfBogardanEffect,
    /// `GethsSummonsEffect`: return all chosen target creature cards from graveyards to battlefield under your control
    GethsSummonsEffect,
    /// `ChaosDragonEffect`: each player rolls d20; opponents with max result (and their planeswalkers) can't be attacked by `{this}` this combat
    ChaosDragonEffect,
    /// `WarsTollTapEffect`: tap all lands target player controls
    WarsTollTapEffect,
    /// `WarsTollAttackRestrictionEffect`: if an opponent attacks with a creature, all creatures they control attack if able
    WarsTollAttackRestrictionEffect,
    /// `ManaWebeffect`: tap all lands controller of `item.entering` controls that could produce any mana type it could produce
    ManaWebEffect,
    /// `RiverSongDrawFromBottomEffect`: draw from the bottom of your library instead of the top
    DrawFromBottomEffect,
    /// `AetherRefineryEffect`: double energy counters you get
    AetherRefineryDoubleEnergyEffect,
    /// `AetherRefineryTokenEffect`: may pay 1+ energy to create X/X black Aetherborn token
    AetherRefineryTokenEffect,
    /// `TwistsAndTurnsReplacementEffect`: before a creature you control explores, scry 1
    TwistsAndTurnsScryOnExploreEffect,
    /// `FatespinnerChooseEffect`: target player chooses Draw step, Main phase, or Combat phase to skip this turn
    FatespinnerChooseEffect,
    /// `MeanderingTowershellEffect`: exile `{this}`; return tapped and attacking at declare attackers on your next turn
    MeanderingTowershellEffect,
    /// `MeanderingTowershellReturnEffect`: return `{this}` from exile tapped and attacking
    MeanderingTowershellReturnEffect,
    /// `GideonJuraEffect`: during target opponent's next turn, creatures they control attack `{this}` if able
    GideonJuraEffect,
    /// `CurseOfShakenFaithEffect`: deal `amount` damage to enchanted player
    DamageAttachedPlayerEffect {
        amount: i32,
    },
    /// `BiomancersFamiliarCostReductionEffect`: activated abilities of creatures you control cost `{2}` less (min 1 mana)
    BiomancersFamiliarCostReductionEffect,
    /// `BiomancersFamiliarReplacementEffect`: next time target creature adapts this turn, adapts as though no +1/+1 counters
    BiomancersFamiliarAdaptEffect,
    /// `CorruptedShapeshifterReplacementEffect`: as `{this}` enters face up, choose 3/3 flying, 2/5 vigilance, or 0/12 defender
    CorruptedShapeshifterEffect,
    /// `SirensCallMustAttackEffect`: creatures active player controls attack this turn if able
    SirensCallMustAttackEffect,
    /// `SirensCallDestroyEffect`: destroy non-Wall creatures active player controlled since start of turn that didn't attack
    SirensCallDestroyEffect,
    /// `FatalLoreEffect`: opponent chooses 0..=`max` cards to draw
    OpponentMayDrawUpToEffect {
        max: i32,
    },
    /// `HarshJustice`: this turn whenever an attacking creature deals combat damage to you, it deals that much to its controller
    HarshJusticeCreateDelayedEffect,
    /// `HarshJusticeEffect`: `item.entering` deals `item.x` damage to its controller
    HarshJusticeDamageEffect,
    /// `ProtectiveSphereEffect`: choose a source; prevent all damage it deals to you this turn if it shares a color with spent mana
    ProtectiveSphereEffect,
    /// `PathOfAncestryTriggeredAbility`: when this mana is spent on a creature spell sharing a creature type with your commander, scry 1
    PathOfAncestryRiderEffect,
    /// `StudyHallTriggeredAbility`: when this mana is spent to cast your commander, scry X (times cast from command zone)
    StudyHallRiderEffect,
    /// `AladdinsLampEffect`: next time you would draw this turn, look at top X, put all but 1 on bottom randomly, then draw 1
    AladdinsLampEffect,
    /// Static alternative casting cost (`Aluren`, `Primal Prayers`, `Runeforge Champion`, `Conspiracy Unraveler`, `Weftwalking`, `Nissa, Worldsoul Speaker`)
    StaticAlternativeCostEffect {
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        costs: Vec<CostDef>,
        #[serde(default)]
        any_player: bool,
        #[serde(default)]
        active_first_spell_only: bool,
        #[serde(default)]
        from_zone: String,
        #[serde(default)]
        once_each_turn: bool,
        #[serde(default)]
        mv_le_source_counters: String,
        #[serde(default)]
        rule: String,
    },
    /// `Kadena, Slinking Sorcerer`: first face-down creature spell you cast each turn costs `amount` less
    KadenaCostReductionEffect {
        amount: u32,
    },
    /// `Pyromancer's Goggles`: when this mana is spent on a red instant or sorcery spell, copy it
    PyromancersGogglesRiderEffect,
    /// `Magus Lucea Kane`: next spell or activated ability with X in cost this turn is copied
    MagusLuceaKaneDelayedEffect,
    /// `Sunken Palace`: when this mana is spent to cast a spell or activate an ability, copy it
    SunkenPalaceRiderEffect,
    /// `Skullbriar, the Walking Grave`: counters remain on `{this}` across zones other than hand or library
    SkullbriarEffect,
    /// `Burden of Proof`: attached creature gets +2/+2 if Detective you control, else base PT 1/1
    BurdenOfProofEffect,
    /// `ChaosLordEffect`: `{this}` can attack as though it had haste unless it entered this turn
    AttackAsHasteUnlessEnteredThisTurnEffect,
    /// `SilumgarScavengerBoostEffect`: `{this}` gains haste until EOT if dying creature was exploited this turn
    SilumgarScavengerBoostEffect,
    /// `BoldPlagiaristEffect`: put `item.x` counters of `item.counter_name` on `{this}`
    AddSameCountersSourceEffect,
    /// `Gaze of Pain`: this turn, whenever a creature you control attacks unblocked, may deal its power to target creature and assign no combat damage
    GazeOfPainCreateDelayedEffect,
    /// `Gaze of Pain` delayed trigger resolution
    GazeOfPainDamageEffect,
    /// `Glyph of Life`: this turn, whenever target Wall is dealt damage by an attacking creature, gain that much life
    GlyphOfLifeCreateDelayedEffect,
    /// `Rebellion of the Flamekin`: create 3/1 Elemental Shaman token; if won clash (`item.x > 0`), haste until EOT
    RebellionOfTheFlamekinEffect,
    /// `Parnesse, the Subtle Brush`: target opponent may copy `item.entering` spell
    TargetOpponentMayCopySpellEffect,
    /// `Averna, the Chaos Bloom`: as you cascade, may put a land card from among exiled cards onto battlefield tapped
    AvernaEffect,
    /// `Retriever Phoenix`: while in graveyard, may return to battlefield instead of learning
    RetrieverPhoenixEffect,
    /// `Gather Specimens`: creatures entering under an opponent's control this turn enter under your control instead
    GatherSpecimensEffect,
    /// `Foggy Swamp Visions`: exile target creature cards from graveyards, create token copy of each, sacrifice at next your end step
    FoggySwampVisionsEffect,
    /// `DroughtAdditionalCostEffect`: spells (`spells=true`) or activated abilities (`spells=false`) cost additional Sacrifice a Swamp per `{B}`
    DroughtAdditionalCostEffect {
        spells: bool,
    },
    /// `BrutalSuppressionAdditionalCostEffect`: activated abilities of nontoken Rebels cost an additional Sacrifice a land
    BrutalSuppressionAdditionalCostEffect,
    /// `ClashTargetEffect`: clash with target player (`Marvo, Deep Operative`)
    ClashTargetEffect,
    /// `GuileReplacementEffect`: if a spell or ability you control would counter a spell, exile it and you may cast it free
    GuileReplacementEffect,
    /// `InallaArchmageRitualistEffect`: create a hasty token copy of the entering Wizard, exile it at beginning of next end step
    InallaArchmageRitualistEffect,
    /// `TheNecrobloomDredgeEffect`: land cards in your graveyard have dredge 2
    TheNecrobloomDredgeEffect,
    /// `SatoruUmezawaEffect`: creature cards in your hand have ninjutsu `cost`
    GrantNinjutsuHandEffect {
        cost: String,
    },
    /// `FalseDawnManaAddEffect`: until EOT, colored mana you add becomes white instead
    FalseDawnManaAddEffect,
    /// `FalseDawnManaSpendEffect`: until EOT, you may spend white mana as though it were mana of any color
    FalseDawnManaSpendEffect,
    /// `LibraryOfLengEffect`: if an effect causes you to discard a card, you may put it on top of your library instead
    LibraryOfLengEffect,
    /// `NephaliaAcademyEffect`: if a spell or ability an opponent controls causes you to discard a card, may reveal and put on top of library
    NephaliaAcademyEffect,
    /// `StorageMatrixRestrictionEffect`: while untapped, active player chooses artifact, creature, or land during untap step
    StorageMatrixRestrictionEffect,
    /// `DynaheirInvokerAdeptHasteEffect`: you may activate abilities of other creatures you control as though they had haste
    DynaheirHasteEffect,
    /// `DynaheirInvokerAdeptTriggeredAbility`: next nonmana activated ability with 4+ mana spent this turn is copied
    DynaheirDelayedEffect,
    /// `BumiUnleashedEffect`: after this phase, an additional combat phase where only land creatures can attack
    BumiUnleashedEffect,
    /// `LastNightTogetherEffect`: if in main phase, additional combat phase where only target creatures can attack
    LastNightTogetherEffect,
    /// `RepeatedReverberationTriggeredAbility`: next instant/sorcery cast or loyalty ability activated this turn is copied twice
    RepeatedReverberationDelayedEffect,
    /// `DralnusPetEffect`: enters with X +1/+1 counters where X is the discarded creature card's mana value
    DralnusPetEffect,
    /// `ExplosiveSingularityCostReductionEffect`: costs {1} less for each creature tapped with `TapVariableTargetCost`
    ExplosiveSingularityCostReductionEffect,
    /// `HierophantBioTitanCostReductionEffect`: costs {2} less for each counter removed with `RemoveVariableCountersTargetCost`
    HierophantBioTitanCostReductionEffect,
    /// `TannukSteadfastSecondEffect`: artifact cards and red creature cards in your hand have warp `cost`
    GrantWarpHandEffect {
        cost: String,
    },
    /// `KentaroTheSmilingCatCastingEffect`: may pay `{X}` generic (equal to MV) for Samurai spells you cast
    KentaroAlternativeCostEffect,
    /// `MarshlandBloodcasterEffect`: next spell you cast this turn may be paid with life equal to its MV
    MarshlandBloodcasterEffect,
    /// `ScrapWelderEffect`: return target artifact from graveyard to battlefield with haste until EOT
    ScrapWelderEffect,
    /// `CommanderLiaraPortyrCostEffect`: spells you cast from exile this turn cost `{X}` less (X = attacked players)
    CommanderLiaraPortyrCostEffect,
    /// `CommanderLiaraPortyrExileEffect`: exile top X cards (X = attacked players), may cast them until EOT
    CommanderLiaraPortyrExileEffect,
    /// `SkywayRobberCastForFreeEffect`: may cast an artifact/instant/sorcery from among cards exiled with source free
    SkywayRobberCastForFreeEffect,
    /// `HaldanAvidArcanistCastFromExileEffect`: may play noncreature cards from exile with fetch counters
    HaldanCastFromExileEffect,
    /// `HaldanAvidArcanistSpendAnyManaEffect`: spend mana as any color for fetch-countered exiled spells
    HaldanSpendAnyManaEffect,
    /// `OldManOfTheSeaEffect`: gain control of target creature while source stays tapped and target power <= source power
    OldManOfTheSeaEffect,
    /// `KenessosPriestOfThassaReplacementEffect`: if you would scry N, scry N + 1 instead
    ScryPlusOneEffect,
    /// `KenessosPriestOfThassaActivatedEffect`: look at top card; if Kraken/Leviathan/Octopus/Serpent creature, may put on bf, else may bottom
    KenessosActivatedEffect,
    /// `CombatCalligrapherEffect`: Inklings can't attack you or planeswalkers you control
    CombatCalligrapherEffect,
    /// `CombatCalligrapherTriggeredAbility`: attacking player creates tapped 2/1 W/B Inkling with flying attacking that opponent
    CombatCalligrapherTokenEffect,
    /// `LethalSchemeEffect`: each creature that convoked this spell connives
    LethalSchemeEffect,
    /// `CoffinQueenCreateDelayedTriggerEffect`: when source untaps or you lose control of it, exile that creature
    CoffinQueenCreateDelayedEffect,
    /// `ExtraplanarLensImprintEffect`: exile target land you control imprinted on source
    ExtraplanarLensImprintEffect,
    /// `ExtraplanarLensTriggeredAbility`: whenever a land sharing a name with imprinted card taps for mana, add 1 extra mana of that type
    ExtraplanarLensManaEffect,
    /// `WeddingRingEffect`: target opponent creates a token copy of source
    WeddingRingCreateCopyEffect,
    /// `RipplesOfPotentialEffect`: choose any number of controlled permanents proliferated this way and phase them out
    RipplesOfPotentialEffect,
    /// `DeathKissAdjusterTriggeredAbility`: double target/attacking creature's power until end of turn
    DoubleTargetPowerEotEffect,
    /// `DetectivesPhoenixEffect`: you may cast `{this}` from your graveyard using its bestow ability
    BestowFromGraveyardEffect,
    /// `BrokkosMutateFromGraveyardEffect`: you may cast `{this}` from your graveyard using its mutate ability
    MutateFromGraveyardEffect,
    /// `DreamHallsEffect`: rather than pay the mana cost for a spell, its controller may discard a card sharing a color with it
    DreamHallsEffect,
    /// `CagedSunEffect2`: creatures you control of the chosen color get +1/+1
    CagedSunBoostEffect,
    /// `CagedSunTriggeredAbility`: whenever a land's ability adds mana of the chosen color, add one additional mana of that color
    CagedSunManaEffect,
    /// `GauntletOfPowerTapForManaAllTriggeredAbility`: whenever a basic land is tapped for mana of the chosen color, add one additional mana
    GauntletOfPowerManaEffect,
    /// `PrimalAmuletEffect`: if 4+ charge counters on source, may remove them and transform source
    PrimalAmuletEffect,
    /// `PrimalWellspringTriggeredAbility`: when mana is spent on an instant or sorcery spell, copy it
    PrimalWellspringRiderEffect,
    /// `Jade Orb of Dragonkind`: when mana is spent on a Dragon creature spell, +1/+1 counter and hexproof until next turn
    JadeOrbRiderEffect,
    /// `DomriChaosBringerEffect`: add `{R}` or `{G}`; if spent on a creature spell, it gains riot
    DomriChaosBringerEffect,
    /// `DargoTheShipwreckerEffect`: costs `{2}` less per artifact/creature sacrificed with cost or earlier this turn
    DargoCostReductionEffect,
    /// `GorexTheTombshellCostReductionEffect`: costs `{2}` less per creature card exiled with cost
    GorexCostReductionEffect,
    /// `GorexTheTombshellReturnEffect`: return a random card exiled with source to its owner's hand
    GorexReturnEffect,
    /// `MasterOfCrueltiesEffect`: defending player's life becomes 1 and source assigns no combat damage this combat
    MasterOfCrueltiesEffect,
    /// `CurseOfVengeancePlayerLosesTriggeredAbility`: gain X life and draw X cards where X is spite counters on source
    CurseOfVengeanceLoseEffect,
    /// `RevelInSilenceEffect`: opponents can't cast spells or activate planeswalkers' loyalty abilities this turn
    RevelInSilenceEffect,
    /// `GollumObsessedStalkerEffect`: each opponent dealt combat damage by Gollum this game loses life equal to life gained this turn
    GollumObsessedStalkerEffect,
    /// `CarpetOfFlowersTriggeredAbility`: may add up to X mana of any one color where X is Islands target opponent controls
    CarpetOfFlowersEffect,
    /// `ForgeAnewCostEffect`: first equip ability you activate during each of your turns may cost `{0}`
    ForgeAnewCostEffect,
    /// `RanarTheEverWatchfulCostReductionEffect`: first card you foretell each turn costs `{0}`
    RanarCostReductionEffect,
    /// `VolatileStormdrakeEffect`: exchange control with target opponent's creature, get 4 energy, sac it unless pay energy equal to MV
    VolatileStormdrakeEffect,
    /// `FeralEncounterEffect`: look at top 5, may exile a creature card castable this turn, rest bottom random, plus next combat damage trigger
    FeralEncounterEffect,
    /// `FeralEncounterDelayedTriggeredAbility`: target controlled creature deals power damage to up to 1 non-controlled creature
    FeralEncounterCombatEffect,
    /// `GiftOfDoomEffect`: as `{this}` is turned face up, may attach it to a creature
    AsTurnedFaceUpAttachEffect,
    /// `LucyMacLeanPositivelyArmedEffect`: target player creates a token copy of entering token; if opponent, you draw 1
    LucyMacLeanEffect,
    /// `UnpredictableCycloneReplacementEffect`: cycling draw replacement (exile until share card type, cast free, rest bottom random)
    UnpredictableCycloneEffect,
    /// `AdvancingTheSpiritCostEffect`: first power-up ability activated during your turn may cost `{0}`
    AdvancingTheSpiritCostEffect,
    /// `AragornCompanyLeaderTriggeredAbility`: put one of `item.counter_name` counter on up to one other target creature
    AragornCopyCounterEffect,
    /// `FirebenderAscensionTriggeredAbility`: add quest counter; if 4+, may copy triggering ability
    FirebenderAscensionEffect,
    /// `KharnTheBetrayerPreventionEffect`: prevent damage to `{this}` and an opponent of controller's choice gains control
    KharnPreventionEffect,
    /// `AbstruseAppropriationEffect`: exile target nonland permanent; castable as long as exiled, colorless mana spends as any color
    AbstruseAppropriationEffect,
    /// `GandalfOfTheSecretFireTriggeredAbility`: mark spell to exile with 3 time counters and suspend on resolution
    GandalfSuspendSpellEffect,
    /// `MavindaStudentsAdvocateEffect`: target instant/sorcery in your graveyard may be cast this turn (+{8} if not targeting your creature, exile if gy)
    MavindaEffect,
    /// `AnheloThePainterGainCausalityEffect`: first instant or sorcery spell you cast each turn has casualty 2
    AnheloGrantCasualtyEffect,
    /// `OpalPalaceEntersBattlefieldEffect`: when Opal Palace mana is spent on your commander, enters with +1/+1 counters = commander casts
    OpalPalaceRiderEffect,
    /// `StruggleForProjectDrawEffect`: each opponent draws 1, you draw 1 for each drawn
    StruggleForProjectDrawEffect,
    /// `StruggleForProjectRadCountersTriggeredAbility`: target player gets `2 * item.x` rad counters
    GiveRadCountersTwiceXEffect,
    /// `SaviorOfOllenbockEffect`: exile up to one target creature or creature card from graveyard linked to source
    SaviorOfOllenbockExileEffect,
    /// `SaviorOfOllenbockReturnEffect`: put cards exiled with source onto battlefield under owners' control
    SaviorOfOllenbockReturnEffect,
    /// `SuncleanserPreventCountersPermanentEffect`: target creature can't have counters put on it while source on battlefield
    SuncleanserPreventPermanentEffect,
    /// `SuncleanserRemoveCountersPlayerEffect`: target opponent loses all counters
    SuncleanserRemovePlayerCountersEffect,
    /// `SuncleanserPreventCountersPlayerEffect`: target opponent can't get counters while source on battlefield
    SuncleanserPreventPlayerCountersEffect,
    /// `ElvishRefuelerEffect`: during your turn while no exhaust activated, may activate exhaust abilities again
    ElvishRefuelerEffect,
    /// `BreechesBrazenPlundererTriggeredAbility`: exile top card of damaged opponent's library, playable this turn with any color mana
    BreechesExileTopEffect,
    /// `JubilantSkybonder`: spells opponents cast targeting a creature you control with flying cost `{2}` more
    JubilantSkybonderTaxEffect,
    /// `PygmyHippoEffect`: defending player taps lands for mana and loses unspent mana; no combat damage; next main phase add `{C}`
    PygmyHippoEffect,
    /// `RikuOfManyPathsTriggeredAbility`: choose up to `item.x` distinct modes from exile-top / +1/+1+trample / 1/1 Bird
    RikuOfManyPathsEffect,
    /// `DrawDiscardTargetEffect(..., true)`: target player draws `draw` cards then discards `discard` cards at random
    DrawDiscardRandomTargetEffect {
        draw: i32,
        discard: i32,
    },
    /// `BalorEffect`: deals damage to target player equal to cards in their hand
    BalorHandDamageEffect,
    /// `CaptainMarvelApexAvengerEffect`: put `item.x` of `item.counter_name` counters on source
    CopyPutCountersToSourceEffect,
    /// `GoliathDaydreamerExileEffect`: mark resolving instant/sorcery to exile with a dream counter instead of graveyard
    GoliathExileEffect,
    /// `GoliathDaydreamerCastEffect`: cast an instant/sorcery card you own in exile with a dream counter without paying its mana cost
    GoliathCastEffect,
    /// `MossbridgeTrollReplacementEffect`: if `{this}` would be destroyed, regenerate it
    MossbridgeRegenEffect,
    /// `PalaceJailerExileEffect`: exile target creature an opponent controls until an opponent becomes monarch
    PalaceJailerExileEffect,
    /// `SeasonOfTheWitchEffect`: destroy all untapped creatures that didn't attack this turn and could have attacked
    SeasonOfTheWitchEffect,
    /// `TravelingPlagueEffect`: return `{this}` from owner's graveyard to battlefield attached to a creature chosen by leaving creature's controller
    TravelingPlagueReturnEffect,
    /// `AcidicDaggerDestroyNonWallAbility`: until EOT, whenever target creature deals combat damage to a non-Wall creature, destroy it
    AcidicDaggerDestroyNonWallEffect,
    /// `AcidicDaggerSacrificeSourceAbility`: until EOT, when target creature leaves battlefield, sacrifice `{this}`
    AcidicDaggerSacrificeSourceEffect,
    /// `TransmutationFontEffect`: create your choice of a Blood, Clue, or Food token
    TransmutationFontTokenEffect,
    /// `HawkeyeMasterMarksmanEffect`: pay `{1}` up to 3 times; choose that many distinct modes (Net / Explosive / Boomerang)
    HawkeyeTrickArrowsEffect,
    /// `GideonBattleForgedEffect`: target creature an opponent controls attacks `{this}` during its controller's next turn
    GideonBattleForgedMustAttackEffect,
    /// `MarathWillOfTheWildCreateTokenEffect`: create an X/X green Elemental creature token
    CreateXXElementalTokenEffect,
    /// `HopeOfGhirapurCantCastEffect`: until your next turn, target player can't cast noncreature spells
    HopeOfGhirapurCantCastEffect,
    /// `CemeteryGatekeeperEffect`: exile a card from a graveyard linked to source
    CemeteryGatekeeperExileEffect,
    /// `Derevi`: put `{this}` onto the battlefield from the command zone
    PutSourceFromCommandZoneEffect,
    /// `GrenzoHavocRaiserEffect`: goad target creature damaged player controls OR exile top of their library castable EOT
    GrenzoChoiceEffect,
    /// `ZurgoAndOjutaiEffect`: look at top 3, 1 to hand, rest bottom, may return a Dragon you control to hand
    ZurgoAndOjutaiEffect,
    /// `GarlandRoyalKidnapperControlEffect`: gain control of target creature that player controls while they're monarch
    GarlandControlWhileMonarchEffect,
    /// `GarlandRoyalKidnapperSacrificeEffect`: creatures you control but don't own can't be sacrificed
    GarlandCantSacrificeNotOwnedEffect,
    /// `TheTemporalAnchorExileEffect`: exile `item.x` cards from bottom of library linked to source
    TemporalAnchorExileBottomEffect,
    /// `TheTemporalAnchorPlayEffect`: during your turn, may play cards exiled with `{this}`
    TemporalAnchorPlayExiledEffect,
    /// `ParapetThrasherDamageEffect`: deal 4 damage to each opponent other than damaged opponent
    ParapetThrasherDamageOtherOpponentsEffect,
    /// `ArniMetalbrowEffect`: may pay `{1}{R}` to put creature from hand with MV < `item.x` tapped and attacking
    ArniMetalbrowEffect,
    /// `GaleaKindlerOfHopeEffect`: mark cast Equipment spell to attach to target creature you control on ETB
    GaleaGrantAttachEtbEffect,
    /// `NightDealingsSearchEffect`: search library for nonland card with MV == `item.x`, reveal, put in hand, shuffle
    NightDealingsSearchEffect,
    /// `MangarasEquityColorChoiceEffect`: as enters, choose black or red
    ChooseBlackOrRedEffect,
    /// `ZurzothChaosRiderEffect`: you and each attacked player draw 1 then discard 1 at random
    ZurzothDrawDiscardEffect,
    /// `CallForAidEffect`: gain control of all creatures target opponent controls EOT, untap, haste, can't sacrifice/attack
    CallForAidEffect,
    /// `HankyuEffect`: equipped creature has aim-counter tap abilities
    HankyuGrantAbilitiesEffect,
    /// `Hankyu`: put an aim counter on attached Hankyu
    HankyuAddAimCounterEffect,
    /// `Hankyu`: remove all aim counters from attached Hankyu and deal that much damage to any target
    HankyuShootAimCountersEffect,
    /// `KrrikSonOfYawgmothPhyrexianEffect`: for each `{B}` in a cost, controller may pay 2 life instead
    KrrikPhyrexianBlackEffect,
    /// `FblthpLostOnTheRangePlotGivingEffect`: top card of library has plot equal to its mana cost
    FblthpPlotTopEffect,
    /// `NahiriTheUnforgivingRestrictionEffect`: target creature attacks a player each combat if able until your next turn
    NahiriMustAttackEffect,
    /// `NahiriTheUnforgivingTokenEffect`: exile target creature/Equipment from gy, create token copy with haste, exile at next end step
    NahiriExileCopyTokenEffect,
    /// `RideTheAvalancheAsThoughEffect`: next spell you cast this turn has flash
    RideTheAvalancheFlashEffect,
    /// `RideTheAvalancheTriggeredAbility`: next spell you cast this turn puts X +1/+1 counters on target creature
    RideTheAvalancheCountersEffect,
    /// `OgreGeargrabberEffect1`: attach targeted Equipment to source, unattach at end of combat
    OgreGeargrabberAttachEffect,
    /// `SowerOfDiscordEntersBattlefieldEffect`: as enters, choose two players
    SowerChooseTwoPlayersEffect,
    /// `AsmodeusTheArchfiendReplacementEffect`: replace draws with exiling top of library face down linked to source
    AsmodeusDrawReplacementEffect,
    /// `AsmodeusTheArchfiendReturnEffect`: return all cards exiled with source to owner's hand and lose that much life
    AsmodeusReturnExiledEffect,
    /// `GodEternalKefnetDrawCardReplacementEffect`: first draw each turn if instant/sorcery may cast copy for `{2}` less
    KefnetFirstDrawEffect,
    /// `GodEternalKefnet`: delayed trigger to reveal and cast copy of drawn instant/sorcery for `{2}` less
    KefnetCastCopyEffect,
    /// `ProfessorHojoEffect`: first activated ability during your turn targeting controlled creature costs `{2}` less
    ProfessorHojoCostEffect,
    /// `QuicksilverFountainEffect`: put flood counter on target non-Island land; flooded lands are Islands
    QuicksilverFountainFloodEffect,
    /// `QuicksilverFountain`: if all lands on battlefield are Islands, remove all flood counters from them
    QuicksilverFountainClearEffect,
    /// `FishingPoleEffect`: equipped creature has `{1}, {T}, Tap Fishing Pole: Put a bait counter on Fishing Pole`
    FishingPoleGrantEffect,
    /// `FishingPole`: tap attached Fishing Pole and put a bait counter on it
    FishingPoleAddBaitEffect,
    /// `NikoDefiesDestiny`: add `{W}{U}` (spend on foretell/foretold)
    AddManaWUForForetellEffect,
    /// `TheSeaDevilsTrigger`: until EOT, whenever a Salamander deals combat damage to a player, deal that much to target creature they control
    TheSeaDevilsDelayedEffect,
    /// `ElminsterReductionEffect`: next instant or sorcery spell you cast this turn costs `{X}` less
    ElminsterCostReductionEffect,
    /// `ElminsterExileEffect`: exile top card of library, create N 1/1 blue Faerie Dragon tokens with flying
    ElminsterExileTokensEffect,
    /// `MoraugFuryOfAkoumBoostEffect`: each creature you control gets +1/+0 for each time it has attacked this turn
    MoraugAttackBoostEffect,
    /// `MoraugFuryOfAkoumCombatEffect`: additional combat phase after this phase, untapping all creatures you control
    MoraugExtraCombatEffect,
    /// `MrHousePresidentAndCEOTriggeredAbility`: create 3/3 colorless Robot; if rolled 6+, also create Treasure
    MrHouseCreateTokensEffect,
    /// `MrHousePresidentAndCEODieRollEffect`: roll 1 + treasure-mana-spent d6
    MrHouseRollDiceEffect,
    /// `VodalianWarMachineEffect`: destroy all Merfolk tapped this turn to pay for `{this}`'s abilities
    VodalianDestroyMerfolkEffect,
    /// `KheruMindEaterExileEffect`: damaged player exiles a card from hand face down linked to source
    KheruExileHandFaceDownEffect,
    /// `KheruMindEaterEffect`: controller may play cards exiled with `{this}`
    KheruPlayExiledEffect,
    /// `TetravusCreateTokensEffect`: remove any number of +1/+1 counters from `{this}`, create that many 1/1 flying Tetravites
    TetravusCreateTokensEffect,
    /// `TetravusAddCountersEffect`: exile any number of tokens created with `{this}`, put that many +1/+1 counters on `{this}`
    TetravusAddCountersEffect,
    /// `TlincalliHunterAddAltCostEffect`: once each turn, pay `{0}` for a creature spell cast from exile
    TlincalliFreeFromExileEffect,
    /// `RetrievePreyEffect`: exile target creature card from graveyard, castable until end of next turn
    RetrievePreyEffect,
    /// `TombstoneStairwellCreateTokenEffect`: each player creates 2/2 black Zombie with haste for each creature card in their graveyard
    TombstoneCreateTokensEffect,
    /// `TombstoneStairwellDestroyEffect`: destroy all tokens created with `{this}` (can't be regenerated)
    TombstoneDestroyTokensEffect,
    /// `ArboriaEffect`: creatures can't attack a player unless that player cast a spell or put a nontoken permanent onto battlefield on their last turn
    ArboriaRestrictionEffect,
    /// `FarrelsMantleEffect`: enchanted creature deals power+2 damage to another target creature, assigns no combat damage this turn
    FarrelsMantleEffect,
    /// `IllusionistsGambitRemoveFromCombatEffect`: remove all attacking creatures from combat, untap them, add extra combat phase
    IllusionistsGambitEffect,
    /// `TheTwelfthDoctorGainDemonstrateEffect`: first spell cast from non-hand each turn has demonstrate
    TwelfthDoctorGrantDemonstrateEffect,
    /// `PanopticProjektorEffect`: next face-down creature spell cast this turn costs `{3}` less
    PanopticNextFaceDownDiscountEffect,
    /// `PanopticProjektorReplacementEffect`: turn-face-up triggers of your permanents trigger an additional time
    PanopticDoubleTurnFaceUpEffect,
    /// `MeTheImmortalCastEffect`: may cast `{this}` from graveyard by discarding two cards as additional cost
    MeCastFromGraveyardEffect,
    /// `NoctisHeirApparentExileEffect`: exile `{this}`, return tapped and attacking at next declare attackers step
    NoctisWarpStrikeExileEffect,
    /// `SylvanLibraryEffect`: draw 2 additional cards, then choose 2 drawn this turn: pay 4 life or put on top of library
    SylvanLibraryEffect,
    /// `TahngarthFirstMateEffect`: attacking opponent gains control of `{this}` until end of combat, attacking
    TahngarthGainControlAttackingEffect,
    /// `ColfenorsPlansExileEffect`: exile top 7 cards of your library face down linked to `{this}`
    ColfenorsPlansExileSevenEffect,
    /// `ColfenorsPlansPlayCardEffect`: controller may play cards exiled with `{this}`
    ColfenorsPlansPlayExiledEffect,
    /// `AttackIfAbleTargetRandoOpponentSourceEffect`: choose random opponent not attacked last combat -> must attack or tap
    TerritorialHellkiteCombatEffect,
    /// `HenzieToolboxTorreGainBlitzEffect`: creature spells you cast with MV 4+ have blitz equal to mana cost
    HenzieGrantBlitzEffect,
    /// `HenzieToolboxTorreBlitzDiscountEffect`: blitz costs cost `{1}` less per commander cast
    HenzieBlitzDiscountEffect,
    /// `JaceMultiverseArchitectAttackRestrictionEffect`: opponent may pay `{2}`, else their creatures can't attack Jaces you control this turn
    JaceCombatTaxEffect,
    /// `JaceMultiverseArchitectDrawEffect`: draw two cards, then put a card from your hand on bottom of library
    JaceDrawTwoBottomOneEffect,
    /// `TheFourthDoctorPlayFromTopEffect`: once each turn, play historic land or cast historic spell from top of library -> Food token
    FourthDoctorPlayHistoricTopEffect,
    /// `TetraviteTokenEffect`: this creature can't be enchanted
    CantBeEnchantedSourceEffect,
    /// `PlaneswalkEffect`: planeswalk (no-op in non-planar 2p game)
    PlaneswalkEffect,
    /// `IchorElixirEffect`: planar die replacement (no-op in non-planar 2p game)
    IchorElixirEffect,
    /// `FracturedPowerstoneEffect`: roll planar die (no-op in non-planar 2p game)
    RollPlanarDieEffect,
    /// `RingOfMarufEffect`: next time you would draw a card this turn, skip it (no sideboard in 2p game)
    RingOfMarufEffect,
    /// `ProteanHulk`: search library for any number of creature cards with total MV <= 6 onto battlefield
    ProteanHulkSearchEffect,
    /// `MizzixsMasteryOverloadEffect`: exile target (or all) instant/sorcery card(s) from graveyard, copy and may cast free
    MizzixsMasteryEffect {
        #[serde(default)]
        overload: bool,
    },
    /// `EyeOfDuskmantlePlayEffect`: play cards surveilled to graveyard this turn, paying life = MV for spells
    EyeOfDuskmantlePlayEffect,
    /// `ChannelEffect`: until end of turn, pay 1 life to add `{C}`
    ChannelEffect,
    /// `GreenGoblinEffect`: nonland cards in your graveyard have mayhem equal to their mana cost
    GreenGoblinMayhemEffect,
    /// `GainEvokeAbilityEffect`: permanent spells matching filter you cast from hand gain evoke `cost`
    GainEvokeAbilityEffect {
        cost: String,
        filter: Filter,
    },
    /// `AshlingTheLimitlessEffect`: create token copy of sacrificed Elemental with haste EOT, delayed sac unless WUBRG
    AshlingCopyEffect,
    /// `HerigastEruptingNullkiteEffect`: creature spells you cast have emerge equal to their mana cost
    HerigastGrantEmergeEffect,
    /// `AraumiOfTheDeadTideEffect`: target creature card in your graveyard gains encore until EOT
    AraumiGrantEncoreEotEffect,
    /// `ChoosePlaneswalkerTypeEffect`: as enters, choose a planeswalker subtype into `chosen_type`
    ChoosePlaneswalkerTypeEffect,
    /// `DeificationReplacementEffect`: while you control a creature, chosen-type PWs can't drop below 1 loyalty from damage
    DeificationReplacementEffect,
    /// `AmazingSpiderManEffect`: colored legendary spells you cast have web-slinging `{G}{W}{U}`
    AmazingSpiderManGrantWebSlingingEffect,
    /// `JeweledAmuletAddCounterEffect`: note mana spent to pay this activation
    JeweledAmuletNoteManaEffect,
    /// `CAMPEffect`: if target creature shares a color with mana produced by fortified land, create Junk token
    CampJunkEffect,
    /// `GlyphOfReincarnationEffect`: destroy creatures blocked by target Wall, return creature from controller's graveyard
    GlyphOfReincarnationEffect,
    /// `NecroticPlagueEffect`: return `{this}` from owner's graveyard attached to target creature
    NecroticPlagueEffect,
    /// `InvasionPlansEffect`: attacking player chooses how each creature blocks
    InvasionPlansEffect,
    /// `VolosJournalTokenEffect`: note one of cast creature spell's creature types not yet noted
    VolosJournalNoteTypeEffect,
    /// `VoloItinerantScholarEffect`: draw a card per creature type noted for target Volo's Journal
    VoloDrawNotedTypesEffect,
    /// `ZygonInfiltratorEffect`: `{this}` becomes a copy of target creature while it remains tapped
    ZygonCopyWhileTappedEffect,
    /// `TheAethersparkEffect`: while attached to a creature, `{this}` can't be attacked
    AethersparkCantBeAttackedEffect,
    /// `WhipgrassEntangler`: target creature can't attack or block unless controller pays `{1}` per Cleric until EOT
    WhipgrassTaxEotEffect,
    /// `MjolnirHammerOfThorEffect`: double all damage equipped creature would deal
    MjolnirDoubleEquippedDamageEffect,
    /// `LightningStormAddCounterEffect`: put 2 charge counters on `{this}` on stack, may choose new target
    LightningStormAddCountersRetargetEffect,
    /// `RemoveCounterMaintenanceHangarEffect`: remove 1 repair counter from each card in your graveyard
    MaintenanceHangarRemoveRepairEffect,
    /// `MaintenanceHangarEffect`: starship creature cards in your graveyard have Repair 6
    MaintenanceHangarGrantRepairEffect,
    /// `CapricopianEffect`: defending player may reselect which player `{this}` is attacking
    CapricopianReselectEffect,
    /// `SoulSculptorEffect`: target creature becomes an enchantment and loses all abilities until a creature spell is cast
    SoulSculptorEffect,
    /// `LocusOfEnlightenmentEffect`: `{this}` has activated abilities of exiled cards used to craft it
    LocusOfEnlightenmentEffect,
    /// `AssimilationAegisEffect`: equipped creature becomes a copy of a creature card exiled with `{this}`
    AssimilationAegisCopyEffect,
    /// `TivitSellerOfSecretsEffect`: each player votes Evidence (investigate) or Bribery (Treasure)
    TivitVoteEffect,
    /// `AquamorphEntityReplacementEffect`: as enters or turned face up, becomes 5/1 or 1/5
    AquamorphChoiceEffect,
    /// `EmetSelchOfTheThirdSeatEffect`: cast target instant/sorcery from graveyard, exile it if it would go to graveyard
    EmetSelchCastGraveyardEffect,
    /// `OptimusPrimeAutobotLeader`: bolster 2, chosen creature gains trample EOT, when it deals combat damage to a player convert `{this}`
    OptimusBolsterTrampleTransformEffect,
    /// `BladeOfSharedSoulsEffect`: may have attached creature become a copy of target creature while attached
    BladeOfSharedSoulsCopyEffect,
    /// `GuardianAngelEffect`: prevent next X damage to any target this turn
    GuardianAngelEffect,
    /// `TheHolodeckPlayEffect`: once during each of your turns, play a permanent card from your graveyard
    HolodeckPlayEffect,
    /// `RedshiftRocketeerChiefEffect`: put any number of permanent cards from hand onto battlefield
    RedshiftPutPermanentsFromHandEffect,
    /// `KaitoDancingShadowEffect`: may return one of your creatures that dealt combat damage to player, Kaito gets 2 loyalty activations this turn
    KaitoReturnAndTwiceLoyaltyEffect,
    /// `GiantOysterCreateDelayedTriggerEffects`: at your draw step put -1/-1 counter on target; when leaves/untaps remove all -1/-1 counters
    GiantOysterEffect,
    /// `TezzeretCruelMachinistEffect`: put any number of cards from hand onto bf face down as 5/5 artifact creatures
    TezzeretPutFaceDown55Effect,
    /// `SeraphEffect`: return target creature card from graveyard to bf under your control; sac when lose control of Seraph
    SeraphReturnEffect,
    /// `NinjaTeenAbilityEffect` / `NinjaTeenCastEffect`: creature cards in graveyard have sneak `{3}{B}` and can be cast from graveyard
    NinjaTeenGrantSneakEffect,
    /// `UltimaOriginOfOblivionEffect`: while target land has blight counter, loses land types/abilities and has `{T}: Add {C}`
    UltimaBlightLandEffect,
    /// `AgrusKosEternalSoldierEffect`: copy targeting ability for each other creature you control it could target
    AgrusKosCopyAbilityEffect,
    /// `MikeyAndMonaCountersEffect`: target player chooses a creature they control and puts two +1/+1 counters on it
    MikeyAndMonaCountersEffect,
    /// `MikeyAndMonaGraveyardEffect`: target player returns a creature or land card from graveyard to hand
    MikeyAndMonaGraveyardEffect,
    /// `IllusionOfChoiceReplacementEffect`: you choose how each player votes this turn
    IllusionOfChoiceEffect,
    /// `PulseOfLlanowarReplacementEffect`: basic lands you control tapped for mana produce mana of a color of your choice
    PulseOfLlanowarEffect,
    /// `HarvestMageReplacementEffect`: until end of turn, lands you tap for mana produce 1 mana of any color instead
    HarvestMageEffect,
    /// `ChoreographedSparks`: copy target creature spell you control; copy gains haste and end-step sacrifice
    ChoreographedSparksCopyEffect,
    /// `SarevoksTomeEffect`: exile top cards until nonland, may cast it without paying mana cost
    SarevoksTomeEffect,
    /// `TheValeyardChoiceEffect`: opponents facing a villainous choice face it an additional time
    TheValeyardChoiceEffect,
    /// `MysteriousStrangerEffect`: exile targeted instant/sorcery from each graveyard; if 2+, random copy cast free
    MysteriousStrangerEffect,
    /// `PsychicBattleEffect`: each player reveals top of library; unique highest MV may change targets
    PsychicBattleEffect,
    /// `GripOfChaosEffect`: reselect single target of stack object at random
    GripOfChaosEffect,
    /// `RadiantPerformerEffect`: copy target spell/ability with single permanent/player target for each other it could target
    RadiantPerformerEffect,
    /// `ArchnemesisReattachEffect`: attach source Aura to attacking player
    ArchnemesisReattachEffect,
    /// `MimicVatEffect`: exile dying card onto Mimic Vat, return previous imprinted cards to owners' graveyards
    MimicVatEffect,
    /// `MimicVatCreateTokenEffect`: create haste token copy of imprinted card, exile at next end step
    MimicVatCreateTokenEffect,
    /// `SorcererClassEffect`: cast spell deals damage to each opponent equal to instants/sorceries you cast this turn
    SorcererClassEffect,
    /// `CityInABottleSacrificeEffect`: controllers sacrifice other nontoken Arabian Nights permanents
    CityInABottleSacrificeEffect,
    /// `CityInABottleCantPlayEffect`: players can't play/cast Arabian Nights cards
    CityInABottleCantPlayEffect,
    /// `FireballEffect`: deal X damage divided evenly rounded down among targets
    FireballEffect,
    /// `SoundwaveSonicSpyEffect`: exile targeted instant/sorcery from gy, copy, may cast free, if so convert
    SoundwaveSonicSpyEffect,
    /// `SoundwaveSuperiorCaptainEffect`: convert source; if you do, create token
    SoundwaveSuperiorCaptainEffect {
        token: TokenDef,
    },
    /// `TheGrimCaptainEffect`: may put an exiled creature card used to craft source onto bf tapped and attacking
    TheGrimCaptainEffect,
    /// `LostInThoughtRestrictionEffect` / `VolrathsCurseRestrictionEffect`: enchanted creature can't attack/block unless ignored
    IgnoreableAuraRestrictionEffect,
    /// `LostInThoughtCantActivateAbilitiesEffect` / `VolrathsCurseCantActivateAbilitiesEffect`: unless ignored
    IgnoreableAuraCantActivateEffect,
    /// special action effect to ignore source until end of turn (`Lost in Thought`, `Volrath's Curse`, `Damping Engine`)
    IgnoreSourceEffectEot,
    /// `DampingEngineEffect`: player with strictly most permanents can't play lands or cast artifact/creature/enchantment spells unless ignored
    DampingEngineEffect,
    /// `TheFourteenthDoctorRevealEffect`: reveal top 14, Doctors to graveyard, rest bottom random
    TheFourteenthDoctorRevealEffect,
    /// `TheFourteenthDoctorCopyEffect`: enter as copy of a Doctor in your graveyard put there from library this turn, gains haste EOT
    TheFourteenthDoctorCopyEffect,
    /// `ChooseTwoBasicLandTypesEffect`: as enters, choose two basic land types
    ChooseTwoBasicLandTypesEffect,
    /// `IllusionaryTerrainEffect`: basic lands of first chosen type are second chosen type
    IllusionaryTerrainEffect,
    /// `InvasionOfAlaraEffect`: exile until 2 nonlands MV<=4, cast 1 free, 1 to hand, rest bottom random
    InvasionOfAlaraEffect,
    /// `AwakenTheMaelstromEffect`: copy permanent you control, distribute three +1/+1 counters among creatures you control
    AwakenTheMaelstromEffect,
    /// `JurassicParkEffect`: Dinosaur cards in your graveyard have escape (mana cost + exile 3 other cards)
    JurassicParkEffect,
    /// `ShinryuTranscendentRivalEffect`: as source transforms into this face, choose an opponent
    ShinryuChooseOpponentEffect,
    /// `IntellectDevourerExileEffect`: each opponent exiles a card from hand until source leaves; controller may play with any color
    IntellectDevourerExileEffect,
    /// `BaneAlleyBrokerDrawExileEffect`: draw 1, exile 1 from hand face down linked to source
    BaneAlleyBrokerDrawExileEffect,
    /// `BaneAlleyBrokerLookAtCardEffect`: static look at cards exiled with source
    BaneAlleyBrokerLookEffect,
    /// `BaneAlleyBrokerReturnToHandEffect`: return a card exiled with source to owner's hand
    BaneAlleyBrokerReturnEffect,
    /// `WaytaTrainerProdigyEffect`: creature you control dealt damage triggers of permanents you control trigger +1 time
    WaytaTrainerProdigyEffect,
    /// `ZevlorElturelExileTriggeredAbility`: register next-spell delayed copy trigger until EOT
    ZevlorCreateDelayedEffect,
    /// `ZevlorElturelExileEffect`: copy spell for each other opponent targeting them or a permanent they control
    ZevlorCopySpellEffect,
    /// `BaronHelmutZemoBoastEffect`: copy cards exiled by boast cost, cast up to 3 for free
    BaronHelmutZemoBoastEffect,
    /// `DualNatureCreateTokenEffect`: entering nontoken creature's controller creates token copy, tracked on Dual Nature
    DualNatureCreateTokenEffect,
    /// `DualNatureCreatureLeavesEffect`: exile all tokens with same name as leaving nontoken creature
    DualNatureCreatureLeavesEffect,
    /// `DualNatureExileEffect`: exile all tokens created with Dual Nature
    DualNatureLeavesEffect,
    /// `ForgersFoundryCastEffect`: cast any number of cards exiled with source without paying mana costs
    ForgersFoundryCastEffect,
    /// `ForgersFoundryTriggeredAbility` marker static (mana spent on instant/sorcery MV<=3 exiles on resolve)
    ForgersFoundryWatchEffect,
    /// `RodOfAbsorptionTriggeredAbility` marker static (instant/sorcery spells exile on resolve linked to Rod)
    RodOfAbsorptionWatchEffect,
    /// `RodOfAbsorptionCastEffect`: cast any number of cards exiled with source with total MV <= X for free
    RodOfAbsorptionCastEffect,
    /// `ThranPortalManaAbilityContinuousEffect`: source is chosen basic land type in addition to other types
    ThranPortalSubtypeEffect,
    /// `ThranPortalAdditionalCostEffect`: mana abilities of source cost an additional 1 life
    ThranPortalAdditionalCostEffect,
    /// `FishersTalentLevel1Effect`: look at top card, if land may reveal for 1/1 Fish, then draw 1
    FishersTalentLevel1Effect,
    /// `FishersTalentLevel2Effect`: Fish tokens you create become 3/3 Shark tokens instead
    FishersTalentLevel2Effect,
    /// `FishersTalentLevel3Effect`: Shark tokens you create become 8/8 Octopus tokens instead
    FishersTalentLevel3Effect,
    /// `RiskyMoveGetControlEffect`: active player gains control of source
    RiskyMoveGetControlEffect,
    /// `RiskyMoveFlipCoinEffect`: choose a creature you control and an opponent, flip coin, lose -> opponent gains control
    RiskyMoveFlipCoinEffect,
    /// `BlasterCombatDJReplacementEffect`: artifact creatures you control enter with an additional +1/+1 counter
    BlasterCombatDJReplacementEffect,
    /// `BlasterMoraleBoosterEffect`: move up to X +1/+1 counters from source to another target artifact
    BlasterMoraleBoosterEffect,
    /// `GodsendExileEffect`: exile blocked/blocking creature linked to Godsend
    GodsendExileEffect,
    /// `GodsendRuleModifyingEffect`: opponents can't cast spells with same name as cards exiled with Godsend
    GodsendCantCastEffect,
    /// `ChissGoriaForgeTyrantEffect`: exile top 5, may cast 1 artifact spell this turn with affinity for artifacts
    ChissGoriaForgeTyrantEffect,
    /// `SerraParagonPlayEffect`: once each of your turns play land or cast permanent MV<=3 from gy (gains dies->exile+2 life)
    SerraParagonPlayEffect,
    /// `TheEighthDoctorPlayEffect`: once each of your turns play historic land or cast historic perm from gy (exiles on leave)
    TheEighthDoctorPlayEffect,
    /// `ExterminatorMagmarchEffect`: choose nonland perm another opponent controls and copy spell targeting it
    ExterminatorMagmarchEffect,
    /// `GusthasScepterExileEffect`: exile a card from hand face down linked to source
    GusthasScepterExileEffect,
    /// `GusthasScepterReturnEffect`: return a card you own exiled with source to your hand
    GusthasScepterReturnEffect,
    /// `GusthasScepterPutExiledCardsInOwnersGraveyardEffect`: put all cards exiled with source into owners' graveyards
    GusthasScepterLoseControlEffect,
    /// `TheEternalWandererAttackRestrictionEffect`: no more than 1 creature can attack this planeswalker each combat
    TheEternalWandererAttackRestrictionEffect,
    /// `TheEternalWandererExileEffect`: exile up to 1 target artifact/creature, return at owner's next end step
    TheEternalWandererExileEffect,
    /// `TheEternalWandererSacrificeEffect`: for each player choose a creature they control, sac all others
    TheEternalWandererSacrificeEffect,
    /// `ProwlStoicStrategistExileEffect`: exile up to 1 other tapped creature/Vehicle, owner may play while exiled
    ProwlStoicStrategistExileEffect,
    /// `JestersScepterEffect`: exile top 5 cards of target player's library face down linked to source
    JestersScepterExileEffect,
    /// `JestersScepterCounterEffect`: counter target spell if same name as card put into gy for cost
    JestersScepterCounterEffect,
    /// `ObNixilisTheAdversaryCopyEffect`: copy source spell nonlegendary with starting loyalty = item.x
    ObNixilisCasualtyCopyEffect,
    /// `ObNixilisTheAdversaryDiscardEffect`: each opponent discards or loses 2 life; Demon/Devil -> gain 2 life
    ObNixilisDiscardEffect,
    /// `GrimoireThiefExileEffect`: exile top 3 cards of target opponent's library face down linked to source
    GrimoireThiefExileEffect,
    /// `GrimoireThiefCounterspellEffect`: turn exiled cards face up and counter all spells with those names
    GrimoireThiefCounterEffect,
    /// `WeatheredSentinelsAttackerReplacementEffect`: can only attack players who attacked you during their last turn
    WeatheredSentinelsRestrictionEffect,
    /// `KharnTheBetrayer`: reflexive trigger effect giving control of source to the chosen opponent
    KharnGiveControlEffect,
    /// `CamouflageEffect`: this turn, defending players assign blockers to random piles
    CamouflageEffect,
    /// `CelestialDawnToPlainsEffect`: lands you control are Plains
    CelestialDawnToPlainsEffect,
    /// `CelestialDawnToWhiteEffect`: nonland cards/spells/permanents you own/control are white
    CelestialDawnToWhiteEffect,
    /// `CelestialDawnSpendAnyManaEffect`: spend white mana as mana of any color
    CelestialDawnSpendAnyManaEffect,
    /// `CelestialDawnSpendColorlessManaEffect`: spend nonwhite mana only as colorless
    CelestialDawnSpendColorlessManaEffect,
    /// `CelestialReunionEffect`: search for creature with MV <= X, to battlefield if beheld & matches chosen type
    CelestialReunionEffect,
    /// `CharmedPendantManaEffect`: add mana for each colored mana symbol in milled card's mana cost
    CharmedPendantManaEffect,
    /// `ChorusOfTheConclaveReplacementEffect`: may pay extra generic mana on creature spells for +1/+1 counters
    ChorusOfTheConclaveEffect,
    /// `CoramTheUndertakerStaticAbility`: play a land & cast a spell from graveyards put there from libraries this turn
    CoramPlayFromGraveyardEffect,
    /// `CrampedVentsEffect`: deal 6 damage to target opponent creature, gain excess damage as life
    CrampedVentsEffect,
    /// `AccessMazeEffect`: once each of your turns, cast a spell from hand paying life = MV
    AccessMazeEffect,
    /// `CyclopeanTomb.BecomeSwampEffect`: target land with mire counter is a Swamp
    CyclopeanTombBecomeSwampEffect,
    /// `CyclopeanTombCreateTriggeredEffect`: each of your upkeeps, remove all mire counters from a mired land
    CyclopeanTombCreateTriggeredEffect,
    /// `DemonOfFatesDesignCastEffect`: once each of your turns, cast an enchantment spell paying life = MV
    DemonOfFatesDesignCastEffect,
    /// `DuplicityEffect`: exile top 5 cards of your library face down linked to source
    DuplicityEtbEffect,
    /// `DuplicityExileHandEffect`: exile hand face down, put other cards you own exiled with source into hand
    DuplicityExileHandEffect,
    /// `Duplicity`: when you lose control of source, put all cards exiled with it into owners' graveyards
    DuplicityLoseControlEffect,
    /// `Apex Observatory`: choose a card type shared among two exiled craft materials
    ApexObservatoryChooseCardTypeEffect,
    /// `ApexObservatoryEffect`: next spell you cast this turn of chosen type can be cast without paying mana cost
    ApexObservatoryFreeCastEffect,
    /// `GrellPhilosopherEffect`: Horrors you control gain activated abilities of target opponent artifact EOT
    GrellPhilosopherEffect,
    /// `IceCauldronExileEffect`: exile a nonland card from hand; may cast while exiled
    IceCauldronExileEffect,
    /// `IceCauldronNoteManaEffect`: note type and amount of mana spent to pay activation cost
    IceCauldronNoteManaEffect,
    /// `KarnPlayerExileEffect`: target player exiles a card from their hand linked to source
    KarnPlayerExileEffect,
    /// `KarnLiberatedEffect`: restart the game leaving Karn-exiled non-Aura permanents in exile, then put onto bf
    KarnLiberatedRestartEffect,
    /// `KayaSpiritsJusticeCopyEffect`: target token becomes copy of exiled creature card with flying EOT
    KayaSpiritsJusticeCopyEffect,
    /// `KayaSpiritsJusticeExileEffect`: exile a card from a graveyard
    KayaSpiritsJusticeExileEffect,
    /// `KayaSpiritsJusticeAdjuster`: exile target creature you control and up to 1 per other player
    KayaSpiritsJusticeMinus2Effect,
    /// `KrovikanVampireEffect`: put creatures dealt damage by source this turn that died onto bf under your control
    KrovikanVampireEffect,
    /// `LeoninArbiterCantSearchEffect`: players can't search libraries unless they paid {2} this turn
    LeoninArbiterCantSearchEffect,
    /// `LeoninArbiterIgnoreEffect`: activating player ignores source's cant-search effect EOT
    LeoninArbiterIgnoreEffect,
    /// `MartyrdomGainAbilityTargetEffect`: target creature gains "{0}: redirect next 1 damage to it" EOT
    MartyrdomGainAbilityTargetEffect,
    /// `MartyrdomRedirectDamageTargetEffect`: redirect next 1 damage to any target to source creature
    MartyrdomRedirectDamageEffect,
    /// `MasterWarcraftChooseAttackersEffect`: you choose which creatures attack this turn
    MasterWarcraftChooseAttackersEffect,
    /// `MetamorphicAlterationEffect`: enchanted creature is a copy of the creature chosen by source
    MetamorphicAlterationEffect,
    /// `MuseVesselExileEffect`: target player exiles a card from hand linked to source
    MuseVesselExileEffect,
    /// `MuseVessel`: choose a card exiled with source; you may play it this turn
    MuseVesselPlayEffect,
    /// `OppositionAgent`: control opponents while searching libraries; exile found cards to play with any color
    OppositionAgentEffect,
    /// `DinosaurHeaddressChooseEffect`: choose an exiled creature card used to craft source
    DinosaurHeaddressChooseEffect,
    /// `DinosaurHeaddressEffect`: equipped creature is a copy of the last chosen exiled craft card
    DinosaurHeaddressEffect,
    /// `QuicksilverElementalEffect`: source gains all activated abilities of target creature EOT
    QuicksilverElementalEffect,
    /// `QuickSilverElementalBlueManaEffect`: spend blue mana as any color for source's activated abilities
    QuicksilverBlueManaEffect,
    /// `RealityTwistEffect`: Plains->{R}, Swamps->{G}, Mountains->{W}, Forests->{B} when tapped for mana
    RealityTwistEffect,
    /// `SasayaOrochiAscendantFlipEffect`: if 7+ land cards in hand, flip into Sasaya's Essence
    SasayaFlipEffect,
    /// `SasayasEssenceManaEffect`: whenever a land you control is tapped for mana, add 1 mana per other land with same name
    SasayasEssenceManaEffect,
    /// `SavageSummoning`: next creature spell you cast this turn has flash, can't be countered, and enters with +1/+1 counter
    SavageSummoningEffect,
    /// `SenTriplets`: target opponent can't cast spells or activate abilities EOT; you may play cards from their hand
    SenTripletsEffect,
    /// `ShareTheSpoilsExileCardFromEveryoneEffect`: exile top card of each player's library linked to source
    ShareTheSpoilsExileEachEffect,
    /// `ShareTheSpoilsPlayExiledCardEffect`: active player may play a land or cast a spell exiled with source once/turn
    ShareTheSpoilsPlayEffect,
    /// `ShareTheSpoilsExileSingleCardEffect`: exile top card of that player's library linked to source
    ShareTheSpoilsExileTopEffect,
    /// `SharedFateReplacementEffect`: drawing a card exiles top card of chosen opponent's library face down instead
    SharedFateReplacementEffect,
    /// `SharedFatePlayEffect`: players may play cards they exiled with source
    SharedFatePlayEffect,
    /// `SkillBorrowerAbility`: if top card of your library is artifact or creature, source has its activated abilities
    SkillBorrowerEffect,
    /// `TakklemaggotEffect`: return attached to chosen creature, or as non-Aura dealing 1 damage on that player's upkeep
    TakklemaggotEffect,
    /// `TawnossCoffinEffect`: exile target creature and all attached Auras, noting counters
    TawnossCoffinExileEffect,
    /// `TawnossCoffinReturnEffect`: return exiled creature tapped with noted counters and attached exiled Auras
    TawnossCoffinReturnEffect,
    /// `TazriStalwartSurvivorMillEffect`: mill 5, put creature cards with non-mana activated abilities into hand
    TazriMillEffect,
    /// `ToralfGodOfFury`: deal excess noncombat damage (`item.x`) to any target other than that permanent
    ToralfExcessDamageEffect,
    /// `UvildaDeanOfPerfectionEffect`: may exile instant/sorcery from hand with 3 hone counters (cast for {4} less when last removed)
    UvildaExileHoneEffect,
    /// `Uvilda, Dean of Perfection`: upkeep trigger on exiled card removing one hone counter
    UvildaRemoveHoneCounterEffect,
    /// `Uvilda, Dean of Perfection`: trigger when last hone counter is removed to cast the exiled card for {4} less
    UvildaCastHoneCardEffect,
    /// `NassariDeanOfExpressionEffect`: exile top card of each opponent's library; cast spells EOT with any color
    NassariExileOpponentsTopEffect,
    /// `VesuvanDoppelgangerCopyEffect`: may enter/upkeep copy creature keeping color and gaining upkeep copy ability
    VesuvanDoppelgangerCopyEffect,
    /// `VesuvanShapeshifterEffect`: may enter/turn-face-up copy another creature gaining upkeep turn-face-down ability
    VesuvanShapeshifterCopyEffect,
    /// `VesuvanShapeshifterFaceDownEffect`: turn source face down
    TurnSourceFaceDownEffect,
    /// `VolrathsShapeshifterEffect`: while top card of your gy is a creature, copy its full text plus `{2}: Discard a card.`
    VolrathsShapeshifterEffect,
    /// `WordOfCommandEffect`: look at target opponent's hand, choose a card, opponent plays/casts it if able
    WordOfCommandEffect,
    /// `XanatharGuildKingpin`: target opponent can't cast spells EOT; you may play top card of their library with any color
    XanatharEffect,
    /// `NoctisHeirApparentReturnEffect`: return Noctis tapped and attacking; can't be blocked this combat
    NoctisReturnAttackingEffect,
}

/// A number an `Effects` sequence works out before its effects
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "q", rename_all = "snake_case", deny_unknown_fields)]
pub enum Quantity {
    Amount {
        amount: Amount,
    },
    /// a slot's object's power, toughness or mana value, as it is now
    Power {
        of: String,
    },
    Toughness {
        of: String,
    },
    ManaValue {
        of: String,
    },
    /// how many objects the slot has (`cards.size()`), or of them match `filter` (`cards.count(filter, game)`)
    Count {
        of: String,
        #[serde(default)]
        filter: Option<Filter>,
    },
    /// `player.rollDice(outcome, source, game, sides)`: roll a d`sides` (`RandomUtil.nextInt(sides) + 1`)
    RollDie {
        sides: i32,
    },
}

/// A slot an `Effects` sequence names. `what`:
/// - "top_card": the top card of the library of the player in `of` (the controller when it's none)
/// - a pile (Java's `Cards`, kept in insertion order and changed by `PileAddEffect` and `PileRemoveEffect` while the
///   object resolves): "top_cards" (the top `n` of `of`'s library, `getTopCards`), "mill" (the cards `of` mills,
///   `n` of them, `millCards`), "hand" and "graveyard" (`of`'s), "targets" (the first target's objects,
///   `getTargetPointer().getTargets`), "all_targets" (every target of the ability), "empty"
///   (`new CardsImpl()`), "copy" (the slot `from` as it is now), "filtered" (the cards of `from` matching `filter`,
///   `cards.getCards(filter, game)`)
/// - "choose": the cards `who` chooses (`player.choose(outcome, cards, target, source, game)`, or `chooseTarget`):
///   between `min` and `max` of `filter`, from the pile `from`, or from `zone` when there's no pile ("hand" and
///   "graveyard" of `of`, "graveyards": every player's, "battlefield": the permanents, "library": `who` searches
///   their library, `searchLibrary`); a pile itself. Java shows the whole pile and lets only the matching cards be picked; an empty
///   pile isn't asked about, and a zone with nothing to pick isn't asked about when one must be picked
/// - "first": the first card of the pile `from` (`target.getFirstTarget()`), or nothing
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bind {
    pub name: String,
    pub what: String,
    #[serde(default)]
    pub of: Option<String>,
    #[serde(default)]
    pub n: Option<Amount>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub filter: Option<Filter>,
    #[serde(default)]
    pub min: usize,
    #[serde(default)]
    pub max: Option<Amount>,
    #[serde(default)]
    pub who: Option<String>,
    /// "choose" from a zone with `chooseTarget`: nothing to pick isn't asked about, even when none must be
    #[serde(default)]
    pub quiet: bool,
    /// "choose" with `TargetImpl.choose` (`OneShotNonTargetEffect`'s `Targets.choose`): another round of picks after
    /// one that added a card
    #[serde(default)]
    pub rounds: bool,
}

/// A Java null check: the slot has something (`is` ""), a permanent still on the battlefield ("permanent"), or a
/// creature one ("creature"). The slot "source" is the source permanent; "source_lki" the source as it last was
/// (always there for an ability).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Require {
    pub slot: String,
    #[serde(default)]
    pub is: String,
}

/// What an `Effects` sequence is done for, one at a time, each named `name`: "opponents" (`getOpponents`),
/// "players" (`getPlayersInRange`, in seat order), "permanents" of the filter (`getActivePermanents`, battlefield
/// order) or "cards", the objects of the slot `from` (a pile's, in its order)
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Each {
    pub kind: String,
    #[serde(default)]
    pub filter: Option<Filter>,
    pub name: String,
    /// "permanents" only: those the slot's player controls (`getAllActivePermanents(filter, playerId, game)`)
    #[serde(default)]
    pub controller: Option<String>,
    #[serde(default)]
    pub from: Option<String>,
}

/// "if the slot's object matches the filter" (`card.isLand(game)`); `any`: if any of the slot's objects does
/// (`!cards.getCards(filter, game).isEmpty()`, and with no filter `!cards.isEmpty()`); `cmp`: if the number of the
/// slot's objects that do compares so with `n` ("==", "!=", "<", "<=", ">", ">=": `cards.size() == 2`, a `switch`)
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct When {
    pub slot: String,
    pub filter: Filter,
    #[serde(default)]
    pub any: bool,
    #[serde(default)]
    pub cmp: Option<String>,
    #[serde(default)]
    pub n: i32,
}

/// `player.chooseUse(…)`: the slot's player is asked (the controller when it's none)
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct May {
    pub message: String,
    #[serde(default)]
    pub who: Option<String>,
    /// `chooseUse(…) && cost.pay(…)`: a yes counts only once they pay it (a mana or life cost)
    #[serde(default)]
    pub pay: Vec<CostDef>,
}

/// The spell ability of an instant or sorcery: what it does when it resolves. A modal spell ("choose one") has
/// `modes` instead, the first being the spell ability's own effects and targets.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct SpellDef {
    /// the spell ability's rule text, as Java prints it (lower case: auto-targeting reads it)
    #[serde(default)]
    pub rule: String,
    #[serde(default)]
    pub effects: Vec<EffectDef>,
    #[serde(default)]
    pub targets: Vec<TargetDef>,
    #[serde(default)]
    pub modes: Vec<ModeDef>,
    /// how many modes are chosen ("choose two": 2 and 2)
    #[serde(default = "one")]
    pub min_modes: usize,
    #[serde(default = "one")]
    pub max_modes: usize,
    /// costs on top of the mana cost ("as an additional cost to cast this spell"), paid after the mana
    #[serde(default)]
    pub costs: Vec<CostDef>,
    /// the targets chosen instead when cast unkicked and kicked (`ConditionalTargetAdjuster`); `targets` is then
    /// what either could target
    #[serde(default)]
    pub kicked_targets: Option<(Vec<TargetDef>, Vec<TargetDef>)>,
    /// the same, without and with the gift promised
    #[serde(default)]
    pub gift_targets: Option<(Vec<TargetDef>, Vec<TargetDef>)>,
    /// `Modes.setMoreCondition`: up to this many modes while the condition holds as the modes are chosen
    #[serde(default)]
    pub more_modes: Option<(usize, Condition)>,
    /// `Modes.setMaxPawPrints`: pawprint budget across chosen modes (Season of the Bold)
    #[serde(default)]
    pub max_paw_prints: u32,
    /// `getModes().setChooseController(TargetController.OPPONENT)`: an opponent chooses the spell's modes
    #[serde(default)]
    pub opponent_chooses_modes: bool,
    /// `Modes.setMayChooseSameModeMoreThanOnce`: the same mode can be chosen multiple times
    #[serde(default)]
    pub repeat_modes: bool,
    /// the least X the spell can be cast with (`VariableManaCost.setMinX`)
    #[serde(default)]
    pub min_x: i32,
    /// mode indices whose targets are added by a `TargetAdjuster` after mode selection (`Confront the Past`)
    #[serde(default)]
    pub adjuster_mode_targets: Vec<usize>,
}

/// `Modes`' counts for a modal ability that isn't "choose one": "choose up to one" (`setMinModes(0)`), "choose one or
/// both", "choose two", and "choose one that hasn't been chosen [this turn]" (`setLimitUsageByOnce`)
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeCount {
    #[serde(default = "one")]
    pub min: usize,
    #[serde(default = "one")]
    pub max: usize,
    /// `setMayChooseNone`
    #[serde(default)]
    pub none: bool,
    /// each mode only once while the object stays where it is ("game") or each turn ("turn")
    #[serde(default)]
    pub once: Option<String>,
    /// `getModes().setRandom(true)`: choose a legal mode at random (`Outlaws' Merriment`)
    #[serde(default)]
    pub random: bool,
    /// `getModes().setRandom(cond)`: choose a legal mode at random unless `cond` holds (`Typhoid Mary`)
    #[serde(default)]
    pub random_unless: Option<Box<Condition>>,
    /// `getModes().setMoreCondition(n, cond)`: when `more_condition` holds, max modes increases to `more_max`
    #[serde(default)]
    pub more_max: Option<usize>,
    /// when `more_condition` holds, min modes also increases to `more_min` (`Prophetic Titan`, `Depth Defiler`)
    #[serde(default)]
    pub more_min: Option<usize>,
    #[serde(default)]
    pub more_condition: Option<Condition>,
    /// `The Ruinous Wrecking Crew`: max modes is `min(modes.len(), source.cast_x)`
    #[serde(default)]
    pub max_x: bool,
    /// `BumiKingOfThreeTrialsTriggeredAbility`: dynamic max modes expression
    #[serde(default)]
    pub max_value: Option<Box<Amount>>,
}

impl Default for ModeCount {
    fn default() -> Self {
        ModeCount {
            min: 1,
            max: 1,
            none: false,
            once: None,
            random: false,
            random_unless: None,
            more_max: None,
            more_min: None,
            more_condition: None,
            max_x: false,
            max_value: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ModeDef {
    #[serde(default)]
    pub effects: Vec<EffectDef>,
    #[serde(default)]
    pub targets: Vec<TargetDef>,
    /// a spree mode's additional mana cost
    #[serde(default)]
    pub cost: Option<String>,
    /// a pawprint mode's cost (`withPawPrintValue`)
    #[serde(default)]
    pub paw_print: u32,
}

impl SpellDef {
    /// the effects and targets of mode `i` (of the spell itself when it has no modes)
    pub fn mode(&self, i: usize) -> (&[EffectDef], &[TargetDef]) {
        match self.modes.get(i) {
            Some(m) => (&m.effects, &m.targets),
            None => (&self.effects, &self.targets),
        }
    }
}

/// Abilities of a card, named after the Java ability classes, in the order Java lists them (decision logs name an
/// ability by its place in that list). `rule` is the rule text as Java prints it, `{this}` and all.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "class", deny_unknown_fields)]
pub enum AbilityDef {
    /// casting the card (every nonland card has one)
    SpellAbility,
    /// morph, megamorph or disguise: cast the card face down as a 2/2 creature for {3} (`MorphAbility`,
    /// `DisguiseAbility`, both `SpellAbility`s); turned face up for these costs. The `FaceDownAbility` its card lists
    /// after it is its face-down effect
    /// miracle: when drawn as the first card this turn, may reveal and cast for `cost` (`MiracleAbility`)
    MiracleAbility {
        cost: String,
        #[serde(default)]
        rule: String,
    },
    /// madness: discarded, this card goes to exile instead of the graveyard (`MadnessReplacementEffect`); its
    /// trigger comes after it
    MadnessAbility {
        cost: String,
        #[serde(default)]
        life: i32,
        #[serde(default)]
        rule: String,
    },
    /// disturb: the card's back face cast from its owner's graveyard for `cost` (`DisturbAbility`)
    DisturbAbility {
        cost: String,
        /// the back's spell targets and effects as the ability was made (`super(card.getSecondFaceSpellAbility())`):
        /// ones the card adds to the back after aren't the disturbed spell's
        #[serde(default)]
        back_targets: Option<usize>,
        #[serde(default)]
        back_effects: Option<usize>,
        #[serde(default)]
        rule: String,
    },
    /// a disturbed back face's: put into a graveyard from anywhere, it's exiled instead
    /// (`PutIntoGraveFromAnywhereSourceAbility` with `ExileSourceEffect`)
    DisturbExileAbility {
        #[serde(default)]
        rule: String,
    },
    /// if this would be put into a graveyard from anywhere, reveal it and shuffle it into its owner's library instead
    /// (`PutIntoGraveFromAnywhereSourceAbility` with `RevealAndShuffleIntoLibrarySourceEffect`)
    PutIntoGraveShuffleIntoLibraryAbility {
        #[serde(default)]
        rule: String,
    },
    /// `PutIntoGraveFromAnywhereSourceAbility(ReturnToLibraryPermanentEffect(true))` (`Pulmonic Sliver`):
    /// if this permanent would be put into a graveyard, put it on top of its owner's library instead
    PutIntoGraveToTopLibraryAbility {
        #[serde(default)]
        rule: String,
    },
    /// `ControllerAssignCombatDamageToBlockersAbility` (`Defensive Formation`)
    ControllerAssignCombatDamageToBlockersAbility {
        #[serde(default)]
        rule: String,
    },
    /// `ControllerDivideCombatDamageAbility` (`Butcher Orgg`)
    ControllerDivideCombatDamageAbility {
        #[serde(default)]
        rule: String,
    },
    /// `RepairAbility` (`Maintenance Hangar`)
    RepairAbility {
        #[serde(default)]
        amount: u32,
        #[serde(default)]
        rule: String,
    },
    /// `BellBorcaSpectralSergeantAbility`: note mana value of each card exiled
    BellBorcaNoteExileAbility {
        #[serde(default)]
        rule: String,
    },
    /// `WhileSearchingPlayFromLibraryAbility` (`Panglacial Wurm`)
    WhileSearchingPlayFromLibraryAbility {
        #[serde(default)]
        rule: String,
    },
    /// internal conditional-mana marker for `Snowfall` (spend only to pay cumulative upkeep costs)
    SnowfallManaMarker,
    /// sneak: the spell cast for `cost` instead, returning an unblocked attacker you control to hand, any time it
    /// could be cast at instant speed but only during the declare blockers step (`SneakAbility`, a spell ability)
    SneakAbility {
        cost: String,
        /// the spell ability's effects and targets as it was made (`super(card.getSpellAbility())`): the ones the
        /// card adds after aren't the sneak spell's
        #[serde(default)]
        spell_effects: Option<usize>,
        #[serde(default)]
        spell_targets: Option<usize>,
        /// made before the card's modes were added: the sneak spell has none of them
        #[serde(default)]
        no_modes: bool,
        #[serde(default)]
        rule: String,
    },
    /// web-slinging: the spell cast for `cost` instead, also returning a tapped creature you control to its owner's
    /// hand (`WebSlingingAbility`, a spell ability of its own)
    WebSlingingAbility {
        cost: String,
        /// as sneak's
        #[serde(default)]
        spell_effects: Option<usize>,
        #[serde(default)]
        spell_targets: Option<usize>,
        #[serde(default)]
        rule: String,
    },
    /// awaken: the spell cast for `cost` instead, also targeting a land you control, which gets `amount` +1/+1
    /// counters and becomes a 0/0 Elemental creature with haste (`AwakenAbility`, a spell ability of its own)
    AwakenAbility {
        amount: i32,
        cost: String,
        /// as sneak's
        #[serde(default)]
        spell_effects: Option<usize>,
        #[serde(default)]
        spell_targets: Option<usize>,
        #[serde(default)]
        rule: String,
    },
    /// strive: the spell costs `cost` more for each target of its "any number of" target beyond the first
    /// (`StriveAbility`, a cost increase on the stack)
    StriveAbility {
        cost: String,
        #[serde(default)]
        rule: String,
    },
    /// escalate: the spell's cost again for each mode chosen beyond the first (`EscalateEffect`, a cost increase
    /// added to the spell's costs): mana joins its mana cost, another cost is paid after its own
    EscalateAbility {
        cost: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// bestow: a spell ability of its own, cast for `cost` as an Aura spell with enchant creature; the permanent is an
    /// Aura while attached, a creature again once not (`BestowAbility`, its `BestowTypeEffect` static listed after it)
    BestowAbility {
        cost: String,
        #[serde(default)]
        costs: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// mutate: a spell ability of its own, cast for `cost` targeting a non-Human creature its owner owns; as it
    /// resolves with that target still legal, it merges with it, over or under (`MutateAbility`, 702.140)
    MutateAbility {
        cost: String,
        #[serde(default)]
        rule: String,
    },
    /// prototype: a spell ability of its own, cast with another mana cost (its colors too) and size; the permanent
    /// keeps them (`PrototypeAbility`, its `PrototypeEffect` static listed after it)
    PrototypeAbility {
        mana: String,
        power: i32,
        toughness: i32,
        #[serde(default)]
        rule: String,
    },
    MorphAbility {
        costs: Vec<CostDef>,
        #[serde(default)]
        megamorph: bool,
        #[serde(default)]
        disguise: bool,
        #[serde(default)]
        rule: String,
    },
    /// "{this} becomes a 2/2 face-down creature, with no text, no name, no subtypes, and no mana cost" (the hidden
    /// static of morph and disguise, `BecomesFaceDownCreatureEffect`): it works face down, so a face-down permanent
    /// keeps it
    FaceDownAbility {
        #[serde(default)]
        rule: String,
    },
    /// the special action that turns a face-down permanent face up, paying these costs (`TurnFaceUpAbility`); with
    /// megamorph, a +1/+1 counter on it too
    TurnFaceUpAbility {
        costs: Vec<CostDef>,
        #[serde(default)]
        megamorph: bool,
    },
    /// a Room entering unlocks the door of the half cast (`RoomCard`'s `EntersBattlefieldAbility`)
    RoomEnterUnlockAbility,
    /// a Room's shared type line: only its unlocked doors' names, costs and abilities (`RoomAbility`)
    RoomAbility {
        rule: String,
    },
    /// the special action to unlock a locked door, paying its cost, as a sorcery (`RoomUnlockAbility`)
    RoomUnlockAbility {
        left: bool,
        cost: String,
    },
    /// playing the card (every land has one)
    PlayLandAbility,
    SimpleStaticAbility {
        effects: Vec<EffectDef>,
        #[serde(default)]
        graveyard: bool,
        #[serde(default)]
        rule: String,
    },
    /// a triggered ability: what it triggers on, then what it does (Java's many `…TriggeredAbility` classes, each
    /// one `Trigger`)
    TriggeredAbility {
        on: Trigger,
        effects: Vec<EffectDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        #[serde(default)]
        optional: bool,
        /// an intervening "if", checked as it triggers and as it resolves
        #[serde(default)]
        condition: Option<Condition>,
        /// a condition checked only as it triggers (`withTriggerCondition`)
        #[serde(default)]
        trigger_condition: Option<Condition>,
        /// the effects act on the object or player the event was about (`SetTargetPointer`)
        #[serde(default)]
        set_target_pointer: bool,
        /// the effects act on the controller of the object the event was about (`SetTargetPointer.PLAYER`)
        #[serde(default)]
        set_target_pointer_player: bool,
        /// it triggers at most this many times each turn (`setTriggersLimitEachTurn`)
        #[serde(default)]
        limit_per_turn: Option<u32>,
        /// "do this only once each turn" (`setDoOnlyOnceEachTurn`): a "may" ability that doesn't trigger, or do
        /// anything, again the turn its controller said yes
        #[serde(default)]
        once_each_turn: bool,
        /// a modal ability ("choose one"): its other modes, mode 0 being its own effects and targets
        #[serde(default)]
        modes: Vec<ModeDef>,
        /// how many of its modes are chosen, when it isn't exactly one
        #[serde(default)]
        mode_count: Option<Box<ModeCount>>,
        /// its target is "… that player controls" (`ThatPlayerControlsTargetAdjuster`): on the stack its text names
        /// the player, "(controlled by B)"
        #[serde(default)]
        that_player_controls: bool,
        /// the target's name there when the rule doesn't say "that player controls" (its filter's message)
        #[serde(default)]
        that_player_name: Option<String>,
        /// the target is a card "from that player's graveyard" (`ThatPlayerControlsTargetAdjuster(true)`): "(owned
        /// by B)"
        #[serde(default)]
        that_player_owned: bool,
        /// a card's own trigger class (`src/cards/`): its `checkTrigger` beyond the event `on` names, or its
        /// intervening "if" about the event, checked as it triggers and as it resolves
        #[serde(default)]
        check: Option<crate::rules::cards::TriggerHandler>,
        #[serde(default)]
        rule: String,
    },
    EntersBattlefieldTappedAbility {
        /// "… and doesn't untap during your untap step" (Traxos, Scourge of Kroog:
        /// `DontUntapInControllersUntapStepSourceEffect` added to the same static ability)
        #[serde(default)]
        effects: Vec<EffectDef>,
        rule: String,
    },
    /// a Saga: a lore counter as it enters and after your draw step; sacrificed after chapter `max`
    SagaAbility {
        max: u32,
        rule: String,
    },
    /// a replacement effect applied as it enters (shock lands)
    AsEntersBattlefieldAbility {
        effects: Vec<EffectDef>,
        rule: String,
    },
    /// a replacement effect applied as this Equipment/Aura becomes attached to a creature (Sanctuary Blade)
    AsBecomesAttachedToCreatureSourceAbility {
        effects: Vec<EffectDef>,
        rule: String,
    },
    /// cast from the graveyard for this cost, then exiled
    FlashbackAbility {
        cost: String,
        /// a cost that isn't mana (Lava Dart's "Sacrifice a Mountain")
        #[serde(default)]
        costs: Vec<CostDef>,
        /// `CommanderManaValueAdjuster`: costs {X} less where X is greatest MV of a commander you own on bf/command
        #[serde(default)]
        commander_mv_discount: bool,
        rule: String,
    },
    /// cast from the graveyard for this cost, which tapping a creature reduces by its power, then exiled
    HarmonizeAbility {
        cost: String,
        rule: String,
    },
    /// cast from the graveyard for `cost` and exiling `exile` other cards from it
    EscapeAbility {
        cost: String,
        exile: usize,
        #[serde(default)]
        extra_costs: Vec<CostDef>,
        rule: String,
    },
    /// mayhem: cast from your graveyard for `cost` if you discarded it this turn (`MayhemAbility`)
    MayhemAbility {
        cost: String,
        rule: String,
        /// the mayhem spell's effects, when the card adds them to the mayhem ability made before its spell ability's
        /// (`super(card.getSpellAbility())` copies none of those: Sandman's Quicksand)
        #[serde(default)]
        effects: Vec<EffectDef>,
    },
    /// it enters with this many +1/+1 counters if it escaped
    EscapesWithAbility {
        counters: i32,
        rule: String,
    },
    /// cast from hand for `cost` instead, doing `effects` in place of the spell's (a second spell ability)
    CleaveAbility {
        cost: String,
        effects: Vec<EffectDef>,
        /// the cleaved spell's own targets, when they aren't the spell's (the words in brackets restrict them)
        #[serde(default)]
        targets: Option<Vec<TargetDef>>,
        rule: String,
    },
    /// overload: cast for `cost` instead, with no targets and `effects`, the spell's applied to each permanent its
    /// target could have chosen (a second spell ability, `OverloadAbility`)
    OverloadAbility {
        cost: String,
        effects: Vec<EffectDef>,
        rule: String,
    },
    /// cast for `mana` and `cost` instead: it gains haste and "when this creature dies, draw a card", and it's
    /// sacrificed at the beginning of the next end step (a second spell ability)
    /// gift: you may promise an opponent `name` as you cast it (an instant or sorcery: they get it as it resolves,
    /// `token` or else a card drawn)
    GiftAbility {
        name: String,
        #[serde(default)]
        token: Option<TokenDef>,
        /// the token enters untapped (a Food; the Fish enters tapped)
        #[serde(default)]
        untapped: bool,
        /// `GiftType.EXTRA_TURN` (Perch Protection): opponent takes an extra turn after this one
        #[serde(default)]
        extra_turn: bool,
        rule: String,
    },
    /// spree: the spell's modes each cost more, and one or more are chosen (the modes carry the costs)
    SpreeAbility {
        rule: String,
    },
    /// tiered: choose one of the spell's modes, each with its additional cost
    TieredAbility {
        rule: String,
    },
    /// you may pay `cost` more as you cast it; if you do, when it enters, create a 1/1 token copy of it
    OffspringAbility {
        cost: String,
        rule: String,
    },
    BlitzAbility {
        mana: String,
        #[serde(default)]
        cost: Vec<CostDef>,
        rule: String,
    },
    /// whenever you tap a permanent of the filter for mana, add one more mana of `color` ("C": {C}) (a mana ability
    /// that triggers, resolved at once); with `colorless_made`, only when the mana it made has {C} ("whenever you tap
    /// a permanent for {C}": Forsaken Monument)
    TapForManaAllTriggeredManaAbility {
        filter: Filter,
        color: String,
        rule: String,
        #[serde(default)]
        colorless_made: bool,
        /// "whenever a player taps a land": the filter is matched as Java's `filter.match` does, with no "you"
        /// unless it says so, and the mana goes to the player who tapped it
        #[serde(default)]
        any_player: bool,
        #[serde(default)]
        condition: Option<Condition>,
        /// `BarbflareGremlinEffect`: after adding the extra mana, the tapped permanent deals 1 damage to its controller
        #[serde(default)]
        damage_controller: bool,
    },
    /// "whenever enchanted land is tapped for mana, its controller adds …" (`EnchantedTappedTriggeredManaAbility`, a
    /// mana ability that triggers, resolved at once): `amount` mana of `color` ("any": each asked, as
    /// `ChoiceColor`), to the land's controller or, with `aura_controller`, the Aura's (Market Festival)
    EnchantedTappedTriggeredManaAbility {
        color: String,
        amount: u32,
        #[serde(default)]
        dynamic_amount: Option<Amount>,
        #[serde(default)]
        aura_controller: bool,
        rule: String,
    },
    /// the blitz ability's "as it enters" part (Java lists it on its own)
    BlitzEntersAbility {
        rule: String,
    },
    /// cast from hand as though it had flash for its mana cost plus `cost` (a second spell ability, instant timing:
    /// `PayMoreToCastAsThoughtItHadFlashAbility`)
    PayMoreToCastAsThoughtItHadFlashAbility {
        #[serde(default)]
        cost: String,
        #[serde(default)]
        extra_costs: Vec<CostDef>,
        rule: String,
    },
    /// cast from hand for `cost` instead if an opponent lost life this turn (a second spell ability)
    SpectacleAbility {
        cost: String,
        rule: String,
    },
    /// cast from hand for `cost` instead if you've cast another spell this turn (a second spell ability; the spell is
    /// then kicked, for "if its surge cost was paid")
    SurgeAbility {
        cost: String,
        rule: String,
    },
    /// cast from hand for `cost` instead, at sorcery speed; exiled at the next end step, castable from exile on a
    /// later turn
    WarpAbility {
        cost: String,
        #[serde(default)]
        costs: Vec<CostDef>,
        rule: String,
    },
    /// an optional additional cost asked for as the spell is cast
    /// equip: attach this to target creature you control, as a sorcery; `colorless_discount` less when it targets a
    /// colorless creature (Ghostfire Blade), {1} less for each other Equipment you control with `equipment_discount`
    EquipAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        targets: Vec<TargetDef>,
        #[serde(default)]
        colorless_discount: u32,
        /// {1} less for each other Equipment you control (Plate Armor)
        #[serde(default)]
        equipment_discount: bool,
        /// "activate only once each turn" (`setMaxActivationsPerTurn(n)`): at most this many times each turn, 0 for no
        /// limit
        #[serde(default)]
        limit: u32,
        #[serde(default)]
        rule: String,
    },
    /// cast by paying `costs` instead of the mana cost while the condition holds (`AlternativeCostSourceAbility`:
    /// Force of Negation)
    AlternativeCostSourceAbility {
        costs: Vec<CostDef>,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        rule: String,
    },
    /// `AlternativeCostSourceAbility` with attached static effects (e.g. `Qasali Ambusher` granting flash)
    AlternativeCostFlashAbility {
        costs: Vec<CostDef>,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        rule: String,
    },
    /// evoke: cast for this cost instead (an alternative cost); its sacrifice trigger is the next ability
    EvokeAbility {
        cost: String,
        /// the costs that aren't mana (Solitude's "exile a white card from your hand")
        #[serde(default)]
        costs: Vec<CostDef>,
        #[serde(default)]
        rule: String,
        /// the alternative cost's keyword: empty for evoke, "Dash" for dash (gains haste, returned to its owner's
        /// hand at the beginning of the next end step)
        #[serde(default)]
        keyword: String,
    },
    /// `PhasingAbility`
    PhasingAbility,
    /// `LivingMetalAbility`: as long as it's your turn, this Vehicle is also a creature
    LivingMetalAbility,
    /// `RetraceAbility`: cast from your graveyard by discarding a land card in addition to paying its costs
    RetraceAbility {
        #[serde(default)]
        rule: String,
    },
    /// `AssistAbility`: another player can help pay generic mana of this spell's cost
    AssistAbility {
        #[serde(default)]
        rule: String,
    },
    /// `SquadAbility`: repeatable optional additional cost; creates that many token copies on ETB
    SquadAbility {
        #[serde(default)]
        cost: String,
        #[serde(default)]
        costs: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// `MoreThanMeetsTheEyeAbility`: cast this card's back face from hand for its alternate mana cost
    MoreThanMeetsTheEyeAbility {
        cost: String,
        #[serde(default)]
        rule: String,
    },
    /// `DredgeAbility`: if you would draw, you may mill `amount` cards and return this from graveyard to hand
    DredgeAbility {
        amount: usize,
        #[serde(default)]
        rule: String,
    },
    /// `AmplifyAbility`: as this enters, reveal any number of matching-subtype cards from hand for +1/+1 counters
    AmplifyAbility {
        factor: i32,
        #[serde(default)]
        rule: String,
    },
    /// `DevourAbility`: as this enters, you may sacrifice any number of matching creatures to enter with counters
    DevourAbility {
        factor: i32,
        #[serde(default)]
        filter: Filter,
        #[serde(default)]
        filter_msg: String,
        #[serde(default)]
        rule: String,
    },
    /// replicate: pay this cost any number of times as you cast it; a cast trigger copies it that many times
    ReplicateAbility {
        #[serde(default)]
        cost: String,
        #[serde(default)]
        costs: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// conspire: as you cast this spell, you may tap two untapped creatures you control sharing a color with it
    ConspireAbility {
        #[serde(default)]
        java: String,
        #[serde(default)]
        rule: String,
    },
    KickerAbility {
        cost: String,
        rule: String,
        /// additional mana kicker costs (`kickerAbility.addKickerCost(...)`), asked in order after `cost`
        #[serde(default)]
        extra_costs: Vec<String>,
        /// a kicker that isn't mana (`KickerAbility(Cost)`): these costs, paid with the spell's other additional
        /// costs; `cost` is empty then
        #[serde(default)]
        costs: Vec<CostDef>,
        /// `MultikickerAbility`: repeatable kicker cost
        #[serde(default)]
        multi: bool,
        /// `KickerWithAnyNumberModesAbility`: if kicked, choose any number of modes (0..=modes.len())
        #[serde(default)]
        any_number_modes: bool,
        /// minimum X when the kicker cost includes `{X}` (`cost.setMinimumCost(1)`: Thieving Skydiver)
        #[serde(default)]
        min_x: i32,
    },
    /// "Entwine <cost>": as you cast it, you may pay the cost to choose all modes
    EntwineAbility {
        #[serde(default)]
        cost: String,
        /// an entwine that isn't mana (`EntwineAbility(Cost)`): these costs, paid with the spell's other additional
        /// costs; `cost` is empty then
        #[serde(default)]
        costs: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// "Buyback <cost>": as you cast it, you may pay an additional cost; if you do, put it into your hand instead
    /// of your graveyard as it resolves
    BuybackAbility {
        #[serde(default)]
        cost: String,
        #[serde(default)]
        costs: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// "as an additional cost to cast this spell, you may behold a <subtype>" (`BeholdAbility`): asked only when it
    /// can be paid, and the spell is then kicked (`BeheldDragonCondition`)
    BeholdAbility {
        subtype: String,
        #[serde(default)]
        rule: String,
    },
    /// "as an additional cost, you may blight N": N -1/-1 counters on a creature you control
    BlightAbility {
        amount: i32,
        rule: String,
    },
    /// enters with its effects applied (a replacement effect), if the condition holds
    EntersBattlefieldAbility {
        effects: Vec<EffectDef>,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        optional: bool,
        /// none when it's given (Rhythm of the Wild's riot: its own replacement effect does the work)
        #[serde(default)]
        rule: String,
    },
    /// bargain: as it's cast, you may sacrifice an artifact, enchantment, or token (the spell is then kicked);
    /// `discount`: it costs that much less if bargained (Ice Out)
    BargainAbility {
        #[serde(default)]
        discount: u32,
        #[serde(default)]
        rule: String,
    },
    /// casualty `n`: as it's cast, you may sacrifice a creature with power `n` or greater; when you do, copy the spell
    CasualtyAbility {
        n: i32,
        #[serde(default)]
        rule: String,
    },
    /// teamwork `n`: as it's cast, you may tap creatures you control with total power `n` or more (the spell is then
    /// kicked)
    TeamworkAbility {
        n: i32,
        rule: String,
    },
    /// waterbend `amount`: as it's cast, you may waterbend `{amount}` (the spell is then kicked)
    WaterbendAbility {
        amount: u32,
        #[serde(default)]
        rule: String,
    },
    /// "as an additional cost to cast this spell, you may collect evidence `n`" (the spell is then kicked)
    CollectEvidenceAbility {
        n: i32,
        #[serde(default)]
        discount: u32,
        #[serde(default)]
        rule: String,
    },
    /// `DiscardXCardsCostAdjuster`: as an additional cost, discard X cards matching `filter`
    DiscardXCardsCostAdjusterAbility {
        filter: Filter,
        #[serde(default)]
        rule: String,
    },
    /// `ExileCardsFromHandAdjuster`: as it's cast, you may exile any number of cards of the filter from your hand; it
    /// costs less for each (Java takes {4} off per card: it doubles the reduction twice)
    ExileCardsFromHandAdjusterAbility {
        filter: Filter,
        #[serde(default)]
        rule: String,
    },
    /// foretell `cost`: during your turn, pay {2} and exile it from your hand face down; cast it on a later turn for
    /// `cost`
    ForetellAbility {
        cost: String,
        #[serde(default)]
        rule: String,
    },
    /// plot `cost`: as a sorcery, pay it and exile the card from your hand; cast it free as a sorcery on a later turn
    PlotAbility {
        cost: String,
        #[serde(default)]
        rule: String,
    },
    /// suspend, a special action: from hand, pay `cost` and exile it with `time` time counters (as its spell could
    /// be cast); its upkeep and last-counter triggers are the next two abilities
    SuspendAbility {
        time: i32,
        cost: String,
        #[serde(default)]
        rule: String,
    },
    /// "(Gain the next level as a sorcery to add its ability.)"
    ClassReminderAbility,
    /// "If this card is in your opening hand, you may begin the game with it on the battlefield." (before the game)
    LeylineAbility,
    /// "If a player / an opponent would begin an extra turn, that player skips that turn instead."
    SkipExtraTurnsAbility {
        #[serde(default)]
        only_opponents: bool,
        #[serde(default)]
        rule: String,
    },
    /// "You may reveal this card from your opening hand. If you do, at the beginning of your first upkeep, look at
    /// the top four cards …" (Devourer of Destiny's `ChancellorAbility`; the host asks it before the first turn)
    ChancellorAbility,
    /// Other `ChancellorAbility` variants (Sphinx of Foresight, Providence, and the Chancellor cycle)
    ChancellorRevealAbility {
        kind: String,
        #[serde(default)]
        effect: Option<Box<EffectDef>>,
        #[serde(default)]
        rule: String,
    },
    /// it can't attack (given: `CantAttackTargetEffect`)
    CantAttackAbility,
    /// its activated abilities can't be activated (given: Edifice of Authority)
    CantActivateAbilitiesAbility,
    /// "If this card is in your opening hand and you're not the starting player, you may begin the game with it on
    /// the battlefield with a luck counter on it. If you do, exile a card from your hand." (the host asks it)
    GemstoneCavernsAbility,
    /// a Class's next level: activated as a sorcery when the Class is the level below
    ClassLevelAbility {
        level: u32,
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
    },
    ActivateAsSorceryActivatedAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
        #[serde(default)]
        may_activate: Option<String>,
    },
    /// modal sorcery-speed activated ability (`SimpleActivatedAbility.setTiming(TimingRule.SORCERY)` with `addMode`:
    /// Aetheric Amplifier, Moxite Refinery)
    ModalSorceryActivatedAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
        #[serde(default)]
        may_activate: Option<String>,
        #[serde(default)]
        modes: Vec<ModeDef>,
        #[serde(default)]
        mode_count: Option<Box<ModeCount>>,
    },
    /// modal limited/conditional activated ability (`ActivateIfConditionActivatedAbility` or
    /// `LimitedTimesPerTurnActivatedAbility` with `addMode`: Triassic Egg)
    ModalLimitedActivatedAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
        limit: u32,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        sorcery: bool,
        #[serde(default)]
        may_activate: Option<String>,
        #[serde(default)]
        modes: Vec<ModeDef>,
        #[serde(default)]
        mode_count: Option<Box<ModeCount>>,
    },
    /// a planeswalker's `+N:`/`-N:` ability: sorcery speed, one loyalty ability per permanent each turn; its cost
    /// is a `PayLoyaltyCost`
    LoyaltyAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
    },
    /// an activated ability that works at most `limit` times each turn, and only while the condition holds
    LimitedTimesPerTurnActivatedAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
        limit: u32,
        #[serde(default)]
        condition: Option<Condition>,
        /// "… and only as a sorcery" (`setTiming(TimingRule.SORCERY)`)
        #[serde(default)]
        sorcery: bool,
        #[serde(default)]
        may_activate: Option<String>,
    },
    /// activated from hand: pay, exile this from hand, target land gains mana abilities until this is cast from exile
    GiveManaAbilityAndCastSourceAbility {
        cost: Vec<CostDef>,
        effects: Vec<EffectDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        #[serde(default)]
        rule: String,
    },
    /// an activated ability from hand: pay, discard this, draw (`CyclingAbility`)
    CyclingAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
    },
    /// an activated ability from hand with a discard-this cost (`ChannelAbility`); with the legendary discount, {1}
    /// less for each legendary creature you control (`LegendaryCreatureCostAdjuster`)
    /// Ninjutsu: from hand, `cost` and return an unblocked attacker you control: this enters tapped and attacking
    NinjutsuAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        rule: String,
    },
    ChannelAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
        #[serde(default)]
        legendary_discount: bool,
        #[serde(default)]
        sorcery: bool,
        #[serde(default)]
        condition: Option<Condition>,
        /// `SpecialAction` from hand (`Circling Vultures`): discards source immediately without using the stack
        #[serde(default)]
        special_action: bool,
    },
    SimpleActivatedAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        #[serde(default)]
        rule: String,
        /// the least X it can be activated with (`VariableManaCost.setMinX`)
        #[serde(default)]
        min_x: i32,
        /// "this ability can't be copied" (`withCanBeCopied(false)`: Gogo)
        #[serde(default)]
        cant_be_copied: bool,
        /// a modal ability (`addMode`): its other modes, mode 0 being its own effects and targets
        #[serde(default)]
        modes: Vec<ModeDef>,
        #[serde(default)]
        mode_count: Option<Box<ModeCount>>,
        #[serde(default)]
        may_activate: Option<String>,
    },
    /// an activated ability of an emblem or object in the command zone (`SimpleActivatedAbility(Zone.COMMAND, ...)`:
    /// Karn, Living Legacy, Ob Nixilis of the Black Oath)
    CommandZoneActivatedAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
        #[serde(default)]
        sorcery: bool,
    },
    /// an activated ability of a card in your graveyard (`ActivateIfConditionActivatedAbility` with
    /// `Zone.GRAVEYARD`), only while the condition holds, at sorcery speed when `sorcery`
    GraveyardActivatedAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
        #[serde(default)]
        sorcery: bool,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        zones: Vec<String>,
    },
    /// power-up: once each game, and for its mana cost less the turn this entered
    PowerUpAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        rule: String,
    },
    /// exhaust: an activated ability each object can activate only once (`ExhaustAbility`)
    ExhaustAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        #[serde(default)]
        sorcery: bool,
        rule: String,
        /// not exhaust but "activate only once" (`ActivateOncePerGameActivatedAbility`: once per object too, its
        /// activations kept by zone change counter), with a condition
        #[serde(default)]
        once: bool,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        modes: Vec<ModeDef>,
    },
    /// read ahead: a Saga's chapters skipped as it enters don't trigger (`ReadAheadAbility`)
    ReadAheadAbility,
    /// skulk: can't be blocked by creatures with greater power
    SkulkAbility,
    /// "You may have {this} assign its combat damage as though it weren't blocked." (Thorn Elemental): asked as its
    /// combat damage is assigned with blockers (`CombatGroup.assignDamageToBlockers`)
    DamageAsThoughNotBlockedAbility,
    /// intimidate: can be blocked only by artifact creatures and creatures that share a color with it
    IntimidateAbility,
    /// decayed: can't block (its attack trigger is listed on its own)
    DecayedAbility,
    /// this spell can't be countered
    CantBeCounteredSourceAbility,
    FlyingAbility,
    ReachAbility,
    /// it blocks this turn if able (`BlocksIfAbleTargetEffect`, granted until end of turn)
    BlocksIfAbleAbility,
    /// it can attack as though it didn't have defender (`CanAttackAsThoughItDidntHaveDefenderSourceEffect`)
    CanAttackAsThoughNoDefenderAbility,
    /// `CanAttackOnlyAloneAbility` (`Master of Cruelties`): can only attack alone
    CanAttackOnlyAloneAbility,
    /// it must be blocked this turn if able (`MustBeBlockedByAtLeastOneTargetEffect`, granted until end of turn)
    MustBeBlockedIfAbleAbility,
    HasteAbility,
    VigilanceAbility,
    /// `JohanVigilanceAbility`: attacking doesn't cause this creature to tap
    JohanVigilanceAbility,
    /// "You may choose not to untap {this} during your untap step" (`SkipUntapOptionalAbility`)
    SkipUntapOptionalAbility,
    TrampleAbility,
    FirstStrikeAbility,
    DoubleStrikeAbility,
    LifelinkAbility,
    DeathtouchAbility,
    /// damage this deals to a creature is -1/-1 counters instead (`PermanentImpl.checkWither`)
    WitherAbility,
    /// damage this deals to a creature is -1/-1 counters and to a player is poison counters (`InfectAbility`)
    InfectAbility,
    /// can only be blocked by artifact creatures and/or black creatures (`FearAbility`)
    FearAbility,
    /// can only block or be blocked by creatures with shadow (`ShadowAbility`)
    ShadowAbility,
    /// can only be blocked by creatures with horsemanship (`HorsemanshipAbility`)
    HorsemanshipAbility,
    /// can only block or be blocked by creatures with spaceflight (`SpaceflightAbility`)
    SpaceflightAbility,
    /// while this spell is on the stack, players can't cast spells or activate non-mana abilities (`SplitSecondAbility`)
    SplitSecondAbility,
    /// commander marker keyword (`PartnerAbility`)
    PartnerAbility {
        #[serde(default)]
        rule: String,
    },
    /// commander deckbuilding marker (`RulebreakerAbility`)
    RulebreakerAbility {
        #[serde(default)]
        rule: String,
    },
    /// commander pre-game color choice (`CommanderChooseColorAbility`)
    CommanderChooseColorAbility {
        #[serde(default)]
        rule: String,
    },
    /// special action to end a Licid's Aura continuous effect (`LicidSpecialAction`)
    LicidEndAbility {
        cost: String,
        #[serde(default)]
        rule: String,
    },
    /// `{this} can be attached only to a <filter>` (`AttachableToRestrictedAbility`)
    AttachableToRestrictedAbility {
        filter: Filter,
        #[serde(default)]
        rule: String,
    },
    /// whenever a creature without flanking blocks this creature, the blocking creature gets -1/-1 until end of turn
    FlankingAbility,
    /// `BandingAbility` (CR 702.22)
    BandingAbility,
    /// `BandsWithOtherAbility` (CR 702.22)
    BandsWithOtherAbility {
        #[serde(default)]
        subtype: Option<String>,
        #[serde(default)]
        supertype: Option<String>,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        rule: String,
    },
    /// `CastOnlyDuringPhaseStepSourceAbility`: cast this spell only during `phase`/`step` when `condition` holds
    CastOnlyDuringPhaseStepSourceAbility {
        #[serde(default)]
        phase: Option<String>,
        #[serde(default)]
        step: Option<String>,
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        rule: String,
    },
    DefenderAbility,
    /// this can block only creatures with flying
    CanBlockOnlyFlyingAbility,
    /// an Aura: what it can enchant is its spell's target
    EnchantAbility,
    /// when this becomes the target of a spell or ability an opponent controls, counter it unless that player pays
    /// (its effect, a `CounterUnlessPaysEffect`)
    WardAbility {
        effects: Vec<EffectDef>,
        #[serde(default)]
        rule: String,
    },
    /// cascade: when you cast this spell, exile cards from the top of your library until you exile a nonland card
    /// whose mana value is less than this spell's; you may cast it without paying its mana cost; put the rest on the
    /// bottom in a random order (`CascadeAbility`)
    CascadeAbility {
        #[serde(default)]
        rule: String,
    },
    /// ripple N: when you cast this spell, you may reveal the top N cards of your library and cast any with the same
    /// name without paying their mana costs (`RippleAbility`)
    RippleAbility {
        n: u32,
        #[serde(default)]
        rule: String,
    },
    /// haunt: exiles itself haunting target creature when it dies (creatures) or resolves into a graveyard (spells),
    /// and triggers its effect on ETB (creatures) and when the haunted creature dies (`HauntAbility`)
    HauntAbility {
        #[serde(default)]
        creature: bool,
        effects: Vec<EffectDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        #[serde(default)]
        modes: Vec<ModeDef>,
        #[serde(default)]
        rule: String,
    },
    /// this can't block
    CantBlockAbility,
    /// `MuscleBurst.CountAsMuscleBurstAbility` (`Diligent Farmhand`)
    CountAsMuscleBurstAbility,
    /// `FlameBurst.CountAsFlameBurstAbility` (`Pardic Firecat`)
    CountAsFlameBurstAbility,
    /// `VanishingAbility(N)` granted to a permanent (`Maelstrom Djinn`)
    VanishingAbility {
        #[serde(default)]
        amount: i32,
    },
    /// `MayhemLandAbility` (`Oscorp Industries`): may play this land from your graveyard if you discarded it this turn
    MayhemLandAbility,
    /// `TrampleOverPlaneswalkersAbility` (`Thrasta, Tempest's Roar`)
    TrampleOverPlaneswalkersAbility,
    /// this can't be blocked by creatures with power 2 or less
    DauntAbility,
    /// emerge: cast from hand by sacrificing a permanent of the filter (a creature) and paying `cost` reduced by its
    /// mana value (`EmergeAbility`, a spell ability of its own)
    EmergeAbility {
        cost: String,
        #[serde(default)]
        filter: Option<Filter>,
        #[serde(default)]
        rule: String,
    },
    /// offering: cast as though it had flash by sacrificing a permanent of `filter`, reducing its cost by the
    /// sacrificed permanent's mana cost (`OfferingAbility`)
    OfferingAbility {
        filter: Filter,
        #[serde(default)]
        rule: String,
    },
    /// this crews Vehicles as though its power were 2 greater
    CrewIncreasedPowerAbility,
    /// this saddles Mounts and crews Vehicles as though its power were 2 greater
    CrewSaddleIncreasedPowerAbility,
    /// this crews Vehicles using its toughness rather than its power
    CrewWithToughnessAbility,
    /// this saddles Mounts and crews Vehicles using its toughness rather than its power
    CrewSaddleWithToughnessAbility,
    /// this can't be blocked as long as the defending player controls an Island
    IslandwalkAbility,
    /// this can't be blocked as long as the defending player controls a Plains (`PlainswalkAbility`)
    PlainswalkAbility,
    /// … a Swamp (`SwampwalkAbility`)
    SwampwalkAbility,
    /// … a Mountain (`MountainwalkAbility`)
    MountainwalkAbility,
    /// … a Forest (`ForestwalkAbility`)
    ForestwalkAbility,
    /// `LandwalkAbility(filter)`: unblockable if defending player controls a matching land
    LandwalkAbility {
        filter: Filter,
        #[serde(default)]
        rule: String,
    },
    /// `ForecastAbility`: activate from hand only during your upkeep and only once each turn
    ForecastAbility {
        cost: Vec<CostDef>,
        effects: Vec<EffectDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        #[serde(default)]
        rule: String,
    },
    /// umbra armor: if the enchanted creature would be destroyed, its damage is removed and this Aura is destroyed
    UmbraArmorAbility,
    /// an adventurer card's adventure spell (its first ability; the card's own spell is the second)
    AdventureCardSpellAbility,
    /// a preparation card's prepare spell (its `prepare`), which only a prepared copy casts
    PrepareCardSpellAbility,
    /// it enters prepared
    EntersPreparedAbility {
        #[serde(default)]
        rule: String,
    },
    OmenCardSpellAbility,
    /// Delve and Convoke: Java counts the graveyard's cards, or the untapped creatures, as mana when it works out
    /// whether the spell can be cast; paying with them is a special action ("special" while paying,
    /// `rules::special_mana_payment`) the shadow games' players never take
    DelveAbility,
    ConvokeAbility,
    /// compleated: a planeswalker enters with two fewer loyalty counters for each phyrexian symbol of its cost paid
    /// with life (`PermanentImpl.entersBattlefield`: `getPhyrexianPaid`)
    CompleatedAbility,
    /// improvise: each untapped artifact you control can pay {1}
    ImproviseAbility,
    /// sunburst: enters with a charge counter (a +1/+1 counter, if a creature) for each color of mana spent to cast it
    SunburstAbility,
    /// if a player casts no spells during their own turn, it becomes night next turn (the front of a werewolf)
    DayboundAbility,
    /// ascend: if you control ten or more permanents, you get the city's blessing for the rest of the game
    AscendAbility,
    /// start your engines!: its controller's speed starts at 1 (a state-based check, `PlayerImpl.initSpeed`)
    StartYourEnginesAbility,
    /// if it's neither day nor night, it becomes day as this enters
    BecomeDayAsEntersAbility,
    /// companion: put the companion from outside the game into your hand for {3}; with no companion (shadow games
    /// have no sideboard) Java never offers it
    CompanionAbility,
    /// storied: if you control three or more artifacts, legendaries and/or Sagas, you have an enduring story for the
    /// rest of the game (`StoriedContinuousEffect`)
    StoriedAbility,
    /// if a player casts at least two spells during their own turn, it becomes day next turn (its back)
    NightboundAbility,
    /// "you may exert this as it attacks"; its `BecomesExertSourceTriggeredAbility` is the next ability
    ExertAbility,
    /// `ExertAbility(ability, true)`: "if this hasn't been exerted this turn, you may exert it as it attacks"
    ExertOnceAbility,
    /// enlist: as it attacks, you may tap another untapped nonattacking creature you control without summoning
    /// sickness; when you do, it gets +X/+0 until end of turn, X that creature's power (`EnlistEffect`)
    EnlistAbility,
    /// splice onto `subtype` `cost`: as you cast a spell of that subtype, you may reveal this card from your hand and
    /// pay the cost; its effects are added to that spell
    SpliceAbility {
        subtype: String,
        cost: String,
        #[serde(default)]
        extra_cost: Option<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// this can't be blocked (`CantBeBlockedSourceAbility`, or given by `CantBeBlockedTargetEffect`)
    CantBeBlockedSourceAbility,
    /// protection from objects of the filter (`ProtectionAbility`)
    ProtectionAbility {
        filter: Filter,
        /// `FilterPermanent`: matches permanents only, not spells on the stack (`ProtectionAbility.java:canTarget`)
        #[serde(default)]
        permanent_only: bool,
    },
    /// protection that does not remove Auras (`ProtectionAbility.setRemovesAuras(false)`: Spectra Ward)
    ProtectionKeepAurasAbility {
        filter: Filter,
        #[serde(default)]
        permanent_only: bool,
    },
    /// creatures of the filter can't block this (given by `CantBeBlockedByCreaturesSourceEffect`)
    CantBeBlockedByAbility {
        filter: Filter,
    },
    MenaceAbility,
    FlashAbility,
    /// rebound: cast from hand, it's exiled as it resolves, and its owner may cast it free at their next upkeep
    ReboundAbility,
    /// paradigm: exiled as it resolves; after you first resolve a spell with this name, cast a copy free each first main
    ParadigmAbility,
    /// devoid: no colors (the card's colors are set empty; this is its keyword)
    DevoidAbility,
    /// toxic N: combat damage to a player also gives them N poison counters
    ToxicAbility {
        amount: i32,
        #[serde(default)]
        rule: String,
    },
    /// changeling: the card is every creature type (`CardDef::all_creature_types`)
    ChangelingAbility,
    HexproofAbility,
    /// this permanent or player can't be the target of spells or abilities (`ShroudAbility`)
    ShroudAbility,
    /// hexproof from a color, "monocolored", "multicolored" or "each_color" (`HexproofFromBlackAbility`…: the
    /// spell's or ability's source object is of it)
    HexproofFromAbility {
        from: String,
        #[serde(default)]
        rule: String,
    },
    /// protection from a color, as an effect grants it (Brave the Elements)
    ProtectionFromColorAbility {
        c: Color,
    },
    IndestructibleAbility,
    /// {T}: Add {W}. The basic land types' mana abilities are these too.
    WhiteManaAbility {
        /// what else activating it does (a pain land's damage)
        #[serde(default)]
        effects: Vec<EffectDef>,
        /// costs besides {T} (Ramunap Ruins' life)
        #[serde(default)]
        cost: Vec<CostDef>,
    },
    BlueManaAbility {
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        cost: Vec<CostDef>,
    },
    BlackManaAbility {
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        cost: Vec<CostDef>,
    },
    RedManaAbility {
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        cost: Vec<CostDef>,
    },
    GreenManaAbility {
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        cost: Vec<CostDef>,
    },
    ColorlessManaAbility {
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        cost: Vec<CostDef>,
        /// it doesn't tap its source (an Eldrazi Scion's "Sacrifice this creature: Add {C}.")
        #[serde(default)]
        no_tap: bool,
        /// how much {C} (Weaver of Currents' two)
        #[serde(default = "one_u32")]
        amount: u32,
        /// {C}{C} instead while a card is exiled with the source (Ugin's Labyrinth)
        #[serde(default)]
        two_if_exiled: bool,
        /// one mana of any color instead while the source has a counter of this kind (Gemstone Caverns' luck)
        #[serde(default)]
        any_color_with: Option<String>,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add` `amount` mana of one color (`SimpleManaAbility` with `Mana.GreenMana(2)`)
    ColoredManaAbility {
        color: Color,
        amount: u32,
        /// what else activating it does (The Great Henge's "You gain 2 life.")
        #[serde(default)]
        effects: Vec<EffectDef>,
        /// its costs besides tapping (or instead of it, `no_tap`)
        #[serde(default)]
        cost: Vec<CostDef>,
        /// it doesn't tap its source (Heritage Druid's "Tap three untapped Elves you control")
        #[serde(default)]
        no_tap: bool,
        /// "if any of that mana is spent on a creature spell, it gains haste until end of turn" (Arena of Glory)
        #[serde(default)]
        creature_spell_haste: bool,
        /// how many times `amount` it counts for while checking what's playable (Skirk Prospector: one per Goblin it
        /// could sacrifice; `BasicManaEffect`'s `netAmount`)
        #[serde(default)]
        net: Option<Amount>,
        /// a `SimpleManaAbility` with its own `ManaEffect` (the chosen color's `AddManaChosenColorEffect`, a Thriving
        /// land's second ability): `ManaUtil.tryToAutoPay` doesn't tell it apart, so every ability is offered
        #[serde(default)]
        simple: bool,
        #[serde(default)]
        rule: String,
    },
    /// A mana ability activated from the player's hand (`SimpleManaAbility(Zone.HAND, …)`)
    HandManaAbility {
        color: Color,
        amount: u32,
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// A mana ability activated from the player's graveyard (`AnyColorManaAbility(Zone.GRAVEYARD, ...)`, `Jack-o'-Lantern`)
    GraveyardAnyColorManaAbility {
        #[serde(default = "one_u32")]
        amount: u32,
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// An exhaust mana ability (`ExhaustManaAbility`, usable once per object: `Loot, the Pathfinder`)
    ExhaustManaAbility {
        make: ManaMake,
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        no_tap: bool,
        #[serde(default)]
        rule: String,
    },
    /// A mana ability with a mana-spent trigger or grant (`ManaSpentDelayedTriggeredAbility`,
    /// `ManaSpentOnSpellGainsAbilityEffect`)
    ManaAbilityWithRider {
        #[serde(default)]
        color: Option<Color>,
        amount: u32,
        #[serde(default)]
        cost: Vec<CostDef>,
        filter: Filter,
        #[serde(default)]
        grant: Option<Box<AbilityDef>>,
        #[serde(default)]
        grant_eot: bool,
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        trigger_rule: String,
        #[serde(default)]
        cant_be_countered: bool,
        #[serde(default)]
        enter_p1p1: bool,
        #[serde(default)]
        rule: String,
    },
    /// `CantHaveMoreThanAmountCountersSourceAbility`: source permanent can't have more than `max` counters of `counter`
    CantHaveMoreThanCountersSourceAbility {
        counter: String,
        max: i32,
        #[serde(default)]
        rule: String,
    },
    /// `EscapesWithAbility` with a delayed ETB trigger (Pharika's Spawn)
    EscapesWithTriggerAbility {
        counters: i32,
        effects: Vec<EffectDef>,
        #[serde(default)]
        rule: String,
    },
    /// `EscapesWithAbility(counters, ability)`: escapes with counters and granted ability (`Skyway Robber`)
    EscapesWithAbilityGranted {
        counters: i32,
        ability: Box<AbilityDef>,
        #[serde(default)]
        rule: String,
    },
    /// `EmptyShrineKannushiProtectionAbility`: protection from the colors of permanents you control
    ProtectionFromControlledColorsAbility {
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add {otherwise}. If <condition>, add {color} instead` (River of Tears)
    ConditionalColorManaAbility {
        color: Color,
        otherwise: Color,
        condition: Condition,
        /// how much of `color` (Leafkin Druid's {G}{G}), and of `otherwise`
        #[serde(default = "one_u32")]
        amount: u32,
        #[serde(default = "one_u32")]
        otherwise_amount: u32,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add {C}*otherwise_amount. If <condition>, add {C}*amount instead` (Sarevok's Tome)
    ConditionalColorlessManaAbility {
        condition: Condition,
        #[serde(default = "one_u32")]
        amount: u32,
        #[serde(default = "one_u32")]
        otherwise_amount: u32,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: For each color among permanents you control, add one mana of that color`
    /// (`AddEachControlledColorManaAbility`: Bloom Tender)
    AddEachControlledColorManaAbility {
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add` `amount` mana of `color`, counted as it's activated (`DynamicManaAbility`: Elvish Archdruid)
    DynamicManaAbility {
        /// none: `{C}` (Powerstone Shard)
        #[serde(default)]
        color: Option<Color>,
        amount: Amount,
        /// its costs besides tapping (Cabal Stronghold's {3}), or instead of it (`no_tap`)
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        no_tap: bool,
        /// "activate only if" (`setCondition`, e.g. Urza's Workshop Metalcraft)
        #[serde(default)]
        condition: Option<Condition>,
        #[serde(default)]
        rule: String,
    },
    /// `{T}[, other costs]: Add one mana of any color` (a Treasure's, with a sacrifice)
    AnyColorManaAbility {
        /// how much of the chosen color (a Lotus's three)
        #[serde(default = "one_u32")]
        amount: u32,
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        cost: Vec<CostDef>,
        /// it doesn't tap its source (Relic of Legends' "Tap an untapped legendary creature you control")
        #[serde(default)]
        no_tap: bool,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add {color}. Activate only if …` (the Verges)
    ActivateIfConditionManaAbility {
        color: Color,
        condition: Condition,
        rule: String,
    },
    /// `{T}[, other costs]: Add one (or `amount`) mana of any color. Activate only if …` (Spire of Industry, Abyssal Lotus)
    ActivateIfConditionAnyColorManaAbility {
        condition: Condition,
        #[serde(default = "one_u32")]
        amount: u32,
        #[serde(default)]
        cost: Vec<CostDef>,
        rule: String,
    },
    /// `{T}: Add one mana of any color among cards matching `filter` in your graveyard` (`The Grey Havens`)
    AnyColorGraveyardCardsManaAbility {
        filter: Filter,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add {color}` (or `amount` of any one color, with no color). Spend this mana only to cast a spell of the
    /// filter (`ConditionalSpellManaBuilder`)
    ConditionalManaAbility {
        #[serde(default)]
        color: Option<Color>,
        #[serde(default = "one_u32")]
        amount: u32,
        /// more than one of any color: in any combination of colors (`getMultiAmount`), not all of one
        #[serde(default)]
        combination: bool,
        #[serde(default)]
        filter: Filter,
        /// and of the source's chosen creature type (Unclaimed Territory)
        #[serde(default)]
        chosen_type: bool,
        /// the spell it's spent on can't be countered (Cavern of Souls)
        #[serde(default)]
        cant_counter: bool,
        /// its costs besides tapping (Great Hall's 1 life)
        #[serde(default)]
        cost: Vec<CostDef>,
        /// spent only to activate abilities of lands (Sunken Citadel), not on spells
        #[serde(default)]
        land_abilities: bool,
        /// spent on activated abilities of creatures too (Castle Garenbrig)
        #[serde(default)]
        creature_abilities: bool,
        /// it makes colorless mana, `amount` of it (Eldrazi Temple)
        #[serde(default)]
        colorless: bool,
        /// spent on activated abilities of permanents of `filter` too (Eldrazi Temple)
        #[serde(default)]
        filter_abilities: bool,
        /// spent on any activated ability too, `filter` limiting only spells (a Powerstone's "can't be spent to cast
        /// a nonartifact spell")
        #[serde(default)]
        any_abilities: bool,
        /// several kinds at once instead of `color` and `amount` (Cormela's {U}{B}{R})
        #[serde(default)]
        mana: Option<Mana>,
        /// it doesn't tap its source (Lord of the Forsaken's "Pay 1 life")
        #[serde(default)]
        no_tap: bool,
        /// what it can be spent on is a card's own builder, written in Rust (`Handler::spend`): `filter` and the
        /// flags above are left out
        #[serde(default)]
        spend: Option<crate::rules::cards::SpendHandler>,
        /// "activate only if" (`ActivateIfConditionManaAbility`, Shrine of the Forsaken Gods)
        #[serde(default)]
        condition: Option<Condition>,
        /// dynamic amount evaluated on activation (`Crucible of the Spirit Dragon`, `Woodland Weavemaster`, `Immortus`,
        /// `Nardole`, `Slobad`, `Seance Board`, `Redshift`, `Vhal`, `Elementalist's Palette`, `Helga`)
        #[serde(default)]
        dynamic_amount: Option<Amount>,
        /// spend on `EquipAbility` activations as well as spells matching `filter` (`Ronin, Shadow Stalker`)
        #[serde(default)]
        equip_abilities: bool,
        /// activations each turn (`Ronin, Shadow Stalker`: once)
        #[serde(default)]
        per_turn: Option<u32>,
        /// spend only on costs that contain `{X}` (`XCostManaCondition`: `Rosheen Meanderer`, `Nexos`, `Elementalist's Palette`)
        #[serde(default)]
        x_cost_only: bool,
        /// can't be spent to cast spells from your hand (`Vhal, Candlekeep Researcher`)
        #[serde(default)]
        not_from_hand: bool,
        /// spend on `ClassLevelAbility` activations as well as spells matching `filter` (`Sorcerer Class`)
        #[serde(default)]
        class_level_abilities: bool,
        /// add two mana of different colors (`ConditionalAddManaOfTwoDifferentColorsAbility`: `Interplanar Beacon`)
        #[serde(default)]
        two_different_colors: bool,
        /// spend only on spells matching `filter` with mana value >= N or `{X}` in their mana cost (`Helga, Skittish Seer`)
        #[serde(default)]
        mv_at_least_or_x: Option<u32>,
        /// `RosheenRoaringProphetManaEffect`: reveal any number of cards with `{X}` in hand, add `{C}{C}` per card
        #[serde(default)]
        reveal_x_hand: bool,
        /// `SquanderedResourcesEffect`: add 1 mana of any type the sacrificed land could produce
        #[serde(default)]
        sacrificed_land_mana: bool,
        #[serde(default)]
        rule: String,
    },
    /// The mana abilities the other classes don't cover: `SimpleManaAbility` with several kinds of mana at once or
    /// mana in any combination of colors, `AddManaOfTwoDifferentColorsEffect`, `AddManaFromColorChoicesEffect`,
    /// `DynamicManaAbility` with `Mana.AnyMana`, `LimitedTimesPerTurnActivatedManaAbility`,
    /// `ActivateIfConditionManaAbility` with more than one mana
    ManaAbility {
        make: ManaMake,
        /// its costs besides tapping (or instead of it, `no_tap`)
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        no_tap: bool,
        /// "activate only if"
        #[serde(default)]
        condition: Option<Condition>,
        /// activations each turn (`LimitedTimesPerTurnActivatedManaAbility`: once)
        #[serde(default)]
        per_turn: Option<u32>,
        /// other effects that happen at once when activated (Astrolabe's delayed draw)
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add one mana of any color in your commander's color identity` (Command Tower). Duels have no
    /// commander: Java still lets it be activated, and it makes nothing.
    CommanderColorIdentityManaAbility {
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        effects: Vec<EffectDef>,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add one mana of any color among` permanents of `filter` you control (Mox Amber; none: no mana)
    AnyColorPermanentTypesManaAbility {
        filter: Filter,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add one mana of any color (`any_type`: or colorless) that a land you control (`opponent`: an opponent
    /// controls) could produce` (`AnyColorLandsProduceManaAbility`: Exotic Orchard, Fellwar Stone, Naga Vitalist;
    /// none: no mana)
    AnyColorLandsProduceManaAbility {
        #[serde(default)]
        opponent: bool,
        #[serde(default)]
        any_type: bool,
        #[serde(default)]
        filter: Option<Filter>,
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// Nykthos: `{2}, {T}`: choose a color, add mana of it equal to your devotion to it
    NykthosShrineToNyxManaAbility {
        cost: Vec<CostDef>,
        #[serde(default)]
        rule: String,
    },
    /// A mana ability whose mana a handler makes (`src/cards/`): a card's own `ManaEffect` in a `SimpleManaAbility`
    /// (Astral Cornucopia's), or its own `ActivatedManaAbilityImpl` (Three Tree City's)
    CardManaAbility {
        handler: crate::rules::cards::ManaHandler,
        /// the effect's constructor arguments, as their text
        #[serde(default)]
        args: Vec<String>,
        /// its costs besides tapping (or instead of it, `no_tap`)
        #[serde(default)]
        cost: Vec<CostDef>,
        #[serde(default)]
        no_tap: bool,
        /// what else activating it does
        #[serde(default)]
        effects: Vec<EffectDef>,
        /// what the transpiler made of the filters the handler asked for
        #[serde(default)]
        filters: Vec<Filter>,
        #[serde(default)]
        rule: String,
    },
    /// `{T}: Add` `amount` mana of the color chosen as it entered (Sunken Citadel; `land_abilities`: only for
    /// abilities of lands). Becomes a `ColoredManaAbility` or a `ConditionalManaAbility` once the color is chosen.
    ChosenColorManaAbility {
        amount: u32,
        #[serde(default)]
        land_abilities: bool,
        /// `ThroneOfEldraineManaEffect`: spend this mana only to cast monocolored spells of the chosen color
        #[serde(default)]
        monocolored_chosen_only: bool,
        #[serde(default)]
        rule: String,
    },
    /// `WitheringWispsActivatedAbility`: activated ability limited per turn to the count of battlefield permanents matching `limit_filter`
    FilterLimitActivatedAbility {
        effects: Vec<EffectDef>,
        cost: Vec<CostDef>,
        #[serde(default)]
        targets: Vec<TargetDef>,
        #[serde(default)]
        rule: String,
        limit_filter: Filter,
    },
    /// `ProtectionFromPlayerAbility` (`True-Name Nemesis`): protection from `obj.chosen_player`
    ProtectionFromChosenPlayerAbility {
        #[serde(default)]
        rule: String,
    },
    /// `CanBlockSpaceflightAbility` (`Exogorth`): can block creatures with spaceflight
    CanBlockSpaceflightAbility,
}

/// What a `ManaAbility` makes.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case", deny_unknown_fields)]
pub enum ManaMake {
    /// these kinds at once (`new Mana(1, 1, 1, 1, 1, 0, 0, 0)`: {W}{U}{B}{R}{G})
    Fixed { mana: Mana },
    /// `amount` of one color the player chooses (`AddManaOfAnyColorEffect(n)`; `DynamicManaEffect` with
    /// `Mana.AnyMana` and one choice)
    AnyOneColor { amount: Amount },
    /// `amount` in any combination of `colors` (`AddManaInAnyCombinationEffect`; `DynamicManaEffect` with
    /// `Mana.AnyMana` and no one choice), asked with `getMultiAmount`; `dynamic` (`DynamicManaEffect`): one
    /// mana is a `ChoiceColor` instead
    Combination {
        amount: Amount,
        colors: Vec<Color>,
        #[serde(default)]
        dynamic: bool,
    },
    /// two mana of different colors (`ManaChoice.chooseTwoDifferentColors`)
    TwoDifferent,
    /// one mana of one of `colors` (`AddManaFromColorChoicesEffect`)
    OneOf { colors: Vec<Color> },
    /// choose a player; that player adds 1 mana of any color they choose (`Spectral Searchlight`) or `{C}` (`Victory Chimes`)
    ChoosePlayer { any_color: bool },
    /// each player adds fixed mana (`Yurlok of Scorch Thrash`)
    EachPlayer { colored: [u32; 5], colorless: u32 },
    /// double each type of unspent mana in controller's mana pool (`Doubling Cube`)
    DoublePool,
    /// `FoodChainManaEffect`: add `exiled_mv + 1` mana of any one color (creature spells only)
    FoodChain,
    /// `JeweledAmuletAddManaEffect`: add one mana of last noted type on `{this}`
    JeweledAmulet,
    /// `RhysticCaveManaEffect`: add one mana of any color unless any opponent pays `{1}`
    RhysticCave,
    /// `RedshiftRocketeerChiefManaEffect`: add X mana of any one color where X is source's power
    RedshiftPower,
    /// `BenthicExplorersManaEffect`: add 1 mana of any type the untapped opponent land could produce
    BenthicExplorers,
    /// `IceCauldronAddManaEffect`: add Ice Cauldron's last noted mana
    IceCauldron,
    /// `TazriStalwartSurvivorManaEffect`: add 1 mana of any of source creature's colors
    TazriCreatureColors,
}

/// An activated ability's parts: rule text, effects, targets, costs, sorcery speed.
pub type Activated<'a> = (&'a str, &'a [EffectDef], &'a [TargetDef], &'a [CostDef], bool);

impl AbilityDef {
    /// This ability's printed rules text, when it stores one (for CR 903.4 color identity scanning).
    pub fn rule_text(&self) -> Option<&str> {
        match self {
            AbilityDef::MiracleAbility { rule, .. }
            | AbilityDef::MadnessAbility { rule, .. }
            | AbilityDef::DisturbAbility { rule, .. }
            | AbilityDef::DisturbExileAbility { rule, .. }
            | AbilityDef::PutIntoGraveShuffleIntoLibraryAbility { rule, .. }
            | AbilityDef::PutIntoGraveToTopLibraryAbility { rule, .. }
            | AbilityDef::ControllerAssignCombatDamageToBlockersAbility { rule, .. }
            | AbilityDef::ControllerDivideCombatDamageAbility { rule, .. }
            | AbilityDef::RepairAbility { rule, .. }
            | AbilityDef::BellBorcaNoteExileAbility { rule, .. }
            | AbilityDef::WhileSearchingPlayFromLibraryAbility { rule, .. }
            | AbilityDef::SneakAbility { rule, .. }
            | AbilityDef::WebSlingingAbility { rule, .. }
            | AbilityDef::AwakenAbility { rule, .. }
            | AbilityDef::StriveAbility { rule, .. }
            | AbilityDef::EscalateAbility { rule, .. }
            | AbilityDef::BestowAbility { rule, .. }
            | AbilityDef::MutateAbility { rule, .. }
            | AbilityDef::PrototypeAbility { rule, .. }
            | AbilityDef::MorphAbility { rule, .. }
            | AbilityDef::FaceDownAbility { rule, .. }
            | AbilityDef::RoomAbility { rule, .. }
            | AbilityDef::SimpleStaticAbility { rule, .. }
            | AbilityDef::TriggeredAbility { rule, .. }
            | AbilityDef::EntersBattlefieldTappedAbility { rule, .. }
            | AbilityDef::SagaAbility { rule, .. }
            | AbilityDef::AsEntersBattlefieldAbility { rule, .. }
            | AbilityDef::AsBecomesAttachedToCreatureSourceAbility { rule, .. }
            | AbilityDef::HarmonizeAbility { rule, .. }
            | AbilityDef::EscapeAbility { rule, .. }
            | AbilityDef::MayhemAbility { rule, .. }
            | AbilityDef::EscapesWithAbility { rule, .. }
            | AbilityDef::CleaveAbility { rule, .. }
            | AbilityDef::OverloadAbility { rule, .. }
            | AbilityDef::GiftAbility { rule, .. }
            | AbilityDef::SpreeAbility { rule, .. }
            | AbilityDef::TieredAbility { rule, .. }
            | AbilityDef::OffspringAbility { rule, .. }
            | AbilityDef::BlitzAbility { rule, .. }
            | AbilityDef::TapForManaAllTriggeredManaAbility { rule, .. }
            | AbilityDef::EnchantedTappedTriggeredManaAbility { rule, .. }
            | AbilityDef::BlitzEntersAbility { rule, .. }
            | AbilityDef::PayMoreToCastAsThoughtItHadFlashAbility { rule, .. }
            | AbilityDef::SpectacleAbility { rule, .. }
            | AbilityDef::SurgeAbility { rule, .. }
            | AbilityDef::WarpAbility { rule, .. }
            | AbilityDef::AlternativeCostSourceAbility { rule, .. }
            | AbilityDef::AlternativeCostFlashAbility { rule, .. }
            | AbilityDef::EvokeAbility { rule, .. }
            | AbilityDef::RetraceAbility { rule, .. }
            | AbilityDef::AssistAbility { rule, .. }
            | AbilityDef::SquadAbility { rule, .. }
            | AbilityDef::MoreThanMeetsTheEyeAbility { rule, .. }
            | AbilityDef::DredgeAbility { rule, .. }
            | AbilityDef::AmplifyAbility { rule, .. }
            | AbilityDef::DevourAbility { rule, .. }
            | AbilityDef::ReplicateAbility { rule, .. }
            | AbilityDef::ConspireAbility { rule, .. }
            | AbilityDef::KickerAbility { rule, .. }
            | AbilityDef::EntwineAbility { rule, .. }
            | AbilityDef::BuybackAbility { rule, .. }
            | AbilityDef::BeholdAbility { rule, .. }
            | AbilityDef::BlightAbility { rule, .. }
            | AbilityDef::EntersBattlefieldAbility { rule, .. }
            | AbilityDef::BargainAbility { rule, .. }
            | AbilityDef::CasualtyAbility { rule, .. }
            | AbilityDef::TeamworkAbility { rule, .. }
            | AbilityDef::WaterbendAbility { rule, .. }
            | AbilityDef::CollectEvidenceAbility { rule, .. }
            | AbilityDef::DiscardXCardsCostAdjusterAbility { rule, .. }
            | AbilityDef::ExileCardsFromHandAdjusterAbility { rule, .. }
            | AbilityDef::ForetellAbility { rule, .. }
            | AbilityDef::PlotAbility { rule, .. }
            | AbilityDef::SuspendAbility { rule, .. }
            | AbilityDef::SkipExtraTurnsAbility { rule, .. }
            | AbilityDef::ChancellorRevealAbility { rule, .. }
            | AbilityDef::ClassLevelAbility { rule, .. }
            | AbilityDef::ActivateAsSorceryActivatedAbility { rule, .. }
            | AbilityDef::ModalSorceryActivatedAbility { rule, .. }
            | AbilityDef::ModalLimitedActivatedAbility { rule, .. }
            | AbilityDef::LoyaltyAbility { rule, .. }
            | AbilityDef::LimitedTimesPerTurnActivatedAbility { rule, .. }
            | AbilityDef::GiveManaAbilityAndCastSourceAbility { rule, .. }
            | AbilityDef::CyclingAbility { rule, .. }
            | AbilityDef::NinjutsuAbility { rule, .. }
            | AbilityDef::ChannelAbility { rule, .. }
            | AbilityDef::SimpleActivatedAbility { rule, .. }
            | AbilityDef::CommandZoneActivatedAbility { rule, .. }
            | AbilityDef::GraveyardActivatedAbility { rule, .. }
            | AbilityDef::PowerUpAbility { rule, .. }
            | AbilityDef::ExhaustAbility { rule, .. }
            | AbilityDef::PartnerAbility { rule, .. }
            | AbilityDef::RulebreakerAbility { rule, .. }
            | AbilityDef::CommanderChooseColorAbility { rule, .. }
            | AbilityDef::LicidEndAbility { rule, .. }
            | AbilityDef::AttachableToRestrictedAbility { rule, .. }
            | AbilityDef::BandsWithOtherAbility { rule, .. }
            | AbilityDef::CastOnlyDuringPhaseStepSourceAbility { rule, .. }
            | AbilityDef::WardAbility { rule, .. }
            | AbilityDef::CascadeAbility { rule, .. }
            | AbilityDef::RippleAbility { rule, .. }
            | AbilityDef::HauntAbility { rule, .. }
            | AbilityDef::EmergeAbility { rule, .. }
            | AbilityDef::OfferingAbility { rule, .. }
            | AbilityDef::LandwalkAbility { rule, .. }
            | AbilityDef::ForecastAbility { rule, .. }
            | AbilityDef::EntersPreparedAbility { rule, .. }
            | AbilityDef::SpliceAbility { rule, .. }
            | AbilityDef::ToxicAbility { rule, .. }
            | AbilityDef::HexproofFromAbility { rule, .. }
            | AbilityDef::ColoredManaAbility { rule, .. }
            | AbilityDef::HandManaAbility { rule, .. }
            | AbilityDef::GraveyardAnyColorManaAbility { rule, .. }
            | AbilityDef::ExhaustManaAbility { rule, .. }
            | AbilityDef::ManaAbilityWithRider { rule, .. }
            | AbilityDef::CantHaveMoreThanCountersSourceAbility { rule, .. }
            | AbilityDef::EscapesWithTriggerAbility { rule, .. }
            | AbilityDef::EscapesWithAbilityGranted { rule, .. }
            | AbilityDef::ProtectionFromControlledColorsAbility { rule, .. }
            | AbilityDef::ConditionalColorlessManaAbility { rule, .. }
            | AbilityDef::AddEachControlledColorManaAbility { rule, .. }
            | AbilityDef::AnyColorManaAbility { rule, .. }
            | AbilityDef::ActivateIfConditionManaAbility { rule, .. }
            | AbilityDef::ActivateIfConditionAnyColorManaAbility { rule, .. }
            | AbilityDef::AnyColorGraveyardCardsManaAbility { rule, .. }
            | AbilityDef::ManaAbility { rule, .. }
            | AbilityDef::CommanderColorIdentityManaAbility { rule, .. }
            | AbilityDef::AnyColorPermanentTypesManaAbility { rule, .. }
            | AbilityDef::AnyColorLandsProduceManaAbility { rule, .. }
            | AbilityDef::NykthosShrineToNyxManaAbility { rule, .. }
            | AbilityDef::CardManaAbility { rule, .. }
            | AbilityDef::ChosenColorManaAbility { rule, .. }
            | AbilityDef::FilterLimitActivatedAbility { rule, .. }
            | AbilityDef::ProtectionFromChosenPlayerAbility { rule, .. } => Some(rule.as_str()),
            _ => None,
        }
    }

    /// This ability's effect list, when it stores one.
    pub fn all_effects(&self) -> &[EffectDef] {
        match self {
            AbilityDef::SimpleStaticAbility { effects, .. }
            | AbilityDef::TriggeredAbility { effects, .. }
            | AbilityDef::EntersBattlefieldTappedAbility { effects, .. }
            | AbilityDef::AsEntersBattlefieldAbility { effects, .. }
            | AbilityDef::AsBecomesAttachedToCreatureSourceAbility { effects, .. }
            | AbilityDef::MayhemAbility { effects, .. }
            | AbilityDef::CleaveAbility { effects, .. }
            | AbilityDef::OverloadAbility { effects, .. }
            | AbilityDef::EquipAbility { effects, .. }
            | AbilityDef::AlternativeCostFlashAbility { effects, .. }
            | AbilityDef::EntersBattlefieldAbility { effects, .. }
            | AbilityDef::ClassLevelAbility { effects, .. }
            | AbilityDef::ActivateAsSorceryActivatedAbility { effects, .. }
            | AbilityDef::ModalSorceryActivatedAbility { effects, .. }
            | AbilityDef::ModalLimitedActivatedAbility { effects, .. }
            | AbilityDef::LoyaltyAbility { effects, .. }
            | AbilityDef::LimitedTimesPerTurnActivatedAbility { effects, .. }
            | AbilityDef::GiveManaAbilityAndCastSourceAbility { effects, .. }
            | AbilityDef::CyclingAbility { effects, .. }
            | AbilityDef::NinjutsuAbility { effects, .. }
            | AbilityDef::ChannelAbility { effects, .. }
            | AbilityDef::SimpleActivatedAbility { effects, .. }
            | AbilityDef::CommandZoneActivatedAbility { effects, .. }
            | AbilityDef::GraveyardActivatedAbility { effects, .. }
            | AbilityDef::PowerUpAbility { effects, .. }
            | AbilityDef::ExhaustAbility { effects, .. }
            | AbilityDef::WardAbility { effects, .. }
            | AbilityDef::HauntAbility { effects, .. }
            | AbilityDef::ForecastAbility { effects, .. }
            | AbilityDef::WhiteManaAbility { effects, .. }
            | AbilityDef::BlueManaAbility { effects, .. }
            | AbilityDef::BlackManaAbility { effects, .. }
            | AbilityDef::RedManaAbility { effects, .. }
            | AbilityDef::GreenManaAbility { effects, .. }
            | AbilityDef::ColorlessManaAbility { effects, .. }
            | AbilityDef::ColoredManaAbility { effects, .. }
            | AbilityDef::ManaAbilityWithRider { effects, .. }
            | AbilityDef::EscapesWithTriggerAbility { effects, .. }
            | AbilityDef::AnyColorManaAbility { effects, .. }
            | AbilityDef::ManaAbility { effects, .. }
            | AbilityDef::CommanderColorIdentityManaAbility { effects, .. }
            | AbilityDef::CardManaAbility { effects, .. }
            | AbilityDef::FilterLimitActivatedAbility { effects, .. } => effects.as_slice(),
            _ => &[],
        }
    }

    /// This ability's cost list, when it stores one (besides `mana_costs()`).
    pub fn all_costs(&self) -> &[CostDef] {
        match self {
            AbilityDef::EscalateAbility { cost, .. }
            | AbilityDef::BlitzAbility { cost, .. }
            | AbilityDef::EquipAbility { cost, .. }
            | AbilityDef::ClassLevelAbility { cost, .. }
            | AbilityDef::ActivateAsSorceryActivatedAbility { cost, .. }
            | AbilityDef::ModalSorceryActivatedAbility { cost, .. }
            | AbilityDef::ModalLimitedActivatedAbility { cost, .. }
            | AbilityDef::LoyaltyAbility { cost, .. }
            | AbilityDef::LimitedTimesPerTurnActivatedAbility { cost, .. }
            | AbilityDef::GiveManaAbilityAndCastSourceAbility { cost, .. }
            | AbilityDef::CyclingAbility { cost, .. }
            | AbilityDef::NinjutsuAbility { cost, .. }
            | AbilityDef::ChannelAbility { cost, .. }
            | AbilityDef::SimpleActivatedAbility { cost, .. }
            | AbilityDef::CommandZoneActivatedAbility { cost, .. }
            | AbilityDef::GraveyardActivatedAbility { cost, .. }
            | AbilityDef::PowerUpAbility { cost, .. }
            | AbilityDef::ExhaustAbility { cost, .. }
            | AbilityDef::ForecastAbility { cost, .. }
            | AbilityDef::BlueManaAbility { cost, .. }
            | AbilityDef::BlackManaAbility { cost, .. }
            | AbilityDef::RedManaAbility { cost, .. }
            | AbilityDef::GreenManaAbility { cost, .. }
            | AbilityDef::ColorlessManaAbility { cost, .. }
            | AbilityDef::ColoredManaAbility { cost, .. }
            | AbilityDef::HandManaAbility { cost, .. }
            | AbilityDef::GraveyardAnyColorManaAbility { cost, .. }
            | AbilityDef::ExhaustManaAbility { cost, .. }
            | AbilityDef::ManaAbilityWithRider { cost, .. }
            | AbilityDef::AnyColorManaAbility { cost, .. }
            | AbilityDef::ActivateIfConditionAnyColorManaAbility { cost, .. }
            | AbilityDef::ConditionalManaAbility { cost, .. }
            | AbilityDef::ManaAbility { cost, .. }
            | AbilityDef::CommanderColorIdentityManaAbility { cost, .. }
            | AbilityDef::AnyColorLandsProduceManaAbility { cost, .. }
            | AbilityDef::NykthosShrineToNyxManaAbility { cost, .. }
            | AbilityDef::CardManaAbility { cost, .. }
            | AbilityDef::FilterLimitActivatedAbility { cost, .. } => cost.as_slice(),
            AbilityDef::BestowAbility { costs, .. }
            | AbilityDef::MorphAbility { costs, .. }
            | AbilityDef::TurnFaceUpAbility { costs, .. }
            | AbilityDef::FlashbackAbility { costs, .. }
            | AbilityDef::WarpAbility { costs, .. }
            | AbilityDef::AlternativeCostSourceAbility { costs, .. }
            | AbilityDef::AlternativeCostFlashAbility { costs, .. }
            | AbilityDef::EvokeAbility { costs, .. }
            | AbilityDef::SquadAbility { costs, .. }
            | AbilityDef::ReplicateAbility { costs, .. }
            | AbilityDef::KickerAbility { costs, .. }
            | AbilityDef::EntwineAbility { costs, .. }
            | AbilityDef::BuybackAbility { costs, .. } => costs.as_slice(),
            _ => &[],
        }
    }

    /// a triggered ability's rule text, effects, targets and whether it's a "may" ability
    pub fn triggered(&self) -> Option<(&str, &[EffectDef], &[TargetDef], bool)> {
        match self {
            AbilityDef::TriggeredAbility { effects, targets, optional, rule, .. } => {
                Some((rule, effects, targets, *optional))
            }
            AbilityDef::WardAbility { effects, rule } => {
                let r = if rule.is_empty()
                    && effects.iter().any(|e| {
                        matches!(
                            e,
                            EffectDef::CounterUnlessPaysEffect { cost, .. }
                                if matches!(cost.as_slice(), [CostDef::SacrificeTargetCost { filter, .. }] if filter.0.is_empty())
                        )
                    })
                {
                    "ward&mdash;Sacrifice a permanent."
                } else {
                    rule.as_str()
                };
                Some((r, effects, &[], false))
            }
            AbilityDef::CascadeAbility { rule } => {
                const CASCADE: &[EffectDef] = &[EffectDef::CascadeEffect];
                let rule = if rule.is_empty() { "cascade" } else { rule.as_str() };
                Some((rule, CASCADE, &[], false))
            }
            AbilityDef::RippleAbility { n, rule } => {
                let (effs, default_rule): (&[EffectDef], &str) = match *n {
                    1 => (
                        &[EffectDef::RippleEffect { n: 1 }],
                        "ripple 1 <i>(When you cast this spell, you may reveal the top one card of your library. You may cast any revealed cards with the same name as this spell without paying their mana costs. Put the rest on the bottom of your library.)</i>",
                    ),
                    2 => (
                        &[EffectDef::RippleEffect { n: 2 }],
                        "ripple 2 <i>(When you cast this spell, you may reveal the top two cards of your library. You may cast any revealed cards with the same name as this spell without paying their mana costs. Put the rest on the bottom of your library.)</i>",
                    ),
                    3 => (
                        &[EffectDef::RippleEffect { n: 3 }],
                        "ripple 3 <i>(When you cast this spell, you may reveal the top three cards of your library. You may cast any revealed cards with the same name as this spell without paying their mana costs. Put the rest on the bottom of your library.)</i>",
                    ),
                    4 => (
                        &[EffectDef::RippleEffect { n: 4 }],
                        "ripple 4 <i>(When you cast this spell, you may reveal the top four cards of your library. You may cast any revealed cards with the same name as this spell without paying their mana costs. Put the rest on the bottom of your library.)</i>",
                    ),
                    5 => (
                        &[EffectDef::RippleEffect { n: 5 }],
                        "ripple 5 <i>(When you cast this spell, you may reveal the top five cards of your library. You may cast any revealed cards with the same name as this spell without paying their mana costs. Put the rest on the bottom of your library.)</i>",
                    ),
                    6 => (
                        &[EffectDef::RippleEffect { n: 6 }],
                        "ripple 6 <i>(When you cast this spell, you may reveal the top six cards of your library. You may cast any revealed cards with the same name as this spell without paying their mana costs. Put the rest on the bottom of your library.)</i>",
                    ),
                    _ => (
                        &[EffectDef::RippleEffect { n: 4 }],
                        "ripple 4 <i>(When you cast this spell, you may reveal the top four cards of your library. You may cast any revealed cards with the same name as this spell without paying their mana costs. Put the rest on the bottom of your library.)</i>",
                    ),
                };
                let rule = if rule.is_empty() { default_rule } else { rule.as_str() };
                Some((rule, effs, &[], false))
            }
            AbilityDef::HauntAbility { effects, targets, rule, .. } => Some((rule, effects, targets, false)),
            _ => None,
        }
    }

    /// what a triggered ability triggers on
    pub fn trigger(&self) -> Option<&Trigger> {
        match self {
            AbilityDef::TriggeredAbility { on, .. } => Some(on),
            _ => None,
        }
    }

    /// a triggered ability's intervening "if", checked when it triggers and again when it resolves
    pub fn trigger_condition(&self) -> Option<&Condition> {
        match self {
            AbilityDef::TriggeredAbility { trigger_condition, .. } => trigger_condition.as_ref(),
            _ => None,
        }
    }

    pub fn intervening_if(&self) -> Option<&Condition> {
        match self {
            AbilityDef::TriggeredAbility { condition, .. } => condition.as_ref(),
            _ => None,
        }
    }

    /// an activated ability's rule text, effects, targets, costs and whether it's sorcery speed
    pub fn activated(&self) -> Option<Activated<'_>> {
        match self {
            AbilityDef::ActivateAsSorceryActivatedAbility { effects, cost, targets, rule, .. }
            | AbilityDef::ModalSorceryActivatedAbility { effects, cost, targets, rule, .. }
            | AbilityDef::ClassLevelAbility { effects, cost, targets, rule, .. } => {
                Some((rule, effects, targets, cost, true))
            }
            AbilityDef::SimpleActivatedAbility { effects, cost, targets, rule, .. }
            | AbilityDef::PowerUpAbility { effects, cost, targets, rule } => {
                Some((rule, effects, targets, cost, false))
            }
            AbilityDef::ExhaustAbility { effects, cost, targets, rule, sorcery, .. } => {
                Some((rule, effects, targets, cost, *sorcery))
            }
            AbilityDef::LoyaltyAbility { effects, cost, targets, rule } => Some((rule, effects, targets, cost, true)),
            AbilityDef::EquipAbility { effects, cost, targets, rule, .. } => Some((rule, effects, targets, cost, true)),
            AbilityDef::CyclingAbility { effects, cost, targets, rule } => Some((rule, effects, targets, cost, false)),
            AbilityDef::GiveManaAbilityAndCastSourceAbility { effects, cost, targets, rule } => {
                Some((rule, effects, targets, cost, false))
            }
            AbilityDef::LimitedTimesPerTurnActivatedAbility { effects, cost, targets, rule, sorcery, .. }
            | AbilityDef::ModalLimitedActivatedAbility { effects, cost, targets, rule, sorcery, .. } => {
                Some((rule, effects, targets, cost, *sorcery))
            }
            AbilityDef::ChannelAbility { effects, cost, targets, rule, sorcery, .. } => {
                Some((rule, effects, targets, cost, *sorcery))
            }
            AbilityDef::ForecastAbility { effects, cost, targets, rule } => Some((rule, effects, targets, cost, false)),
            AbilityDef::NinjutsuAbility { effects, cost, rule } => Some((rule, effects, &[], cost, false)),
            // a special action (no stack): `rules::play` turns it face up
            AbilityDef::TurnFaceUpAbility { costs, .. } => Some(("", &[], &[], costs, false)),
            AbilityDef::GraveyardActivatedAbility { effects, cost, targets, rule, sorcery, .. }
            | AbilityDef::CommandZoneActivatedAbility { effects, cost, targets, rule, sorcery } => {
                Some((rule, effects, targets, cost, *sorcery))
            }
            AbilityDef::FilterLimitActivatedAbility { effects, cost, targets, rule, .. } => {
                Some((rule, effects, targets, cost, false))
            }
            _ => None,
        }
    }

    /// Who may activate this ability (`ActivatedAbilityImpl.mayActivate`)
    pub fn may_activate(&self) -> Option<&str> {
        match self {
            AbilityDef::SimpleActivatedAbility { may_activate, .. }
            | AbilityDef::ActivateAsSorceryActivatedAbility { may_activate, .. }
            | AbilityDef::ModalSorceryActivatedAbility { may_activate, .. }
            | AbilityDef::LimitedTimesPerTurnActivatedAbility { may_activate, .. }
            | AbilityDef::ModalLimitedActivatedAbility { may_activate, .. } => may_activate.as_deref(),
            _ => None,
        }
    }

    /// It works while its permanent is face down (`Ability.getWorksFaceDown`)
    pub fn works_face_down(&self) -> bool {
        matches!(self, AbilityDef::FaceDownAbility { .. })
            || matches!(self, AbilityDef::SimpleStaticAbility { effects, .. }
                if effects.iter().any(|e| matches!(e, EffectDef::AsTurnedFaceUpEffect { .. })))
            || matches!(
                self.trigger(),
                Some(Trigger::TurnedFaceUp | Trigger::EntersOrTurnedFaceUp | Trigger::TurnedFaceUpAll { .. })
            )
    }

    /// Rule text carried directly by a triggered or simple static ability (empty for other variants).
    pub fn ability_rule(&self) -> &str {
        match self {
            AbilityDef::TriggeredAbility { rule, .. } | AbilityDef::SimpleStaticAbility { rule, .. } => rule.as_str(),
            _ => "",
        }
    }

    /// Whether a commander's triggered ability still triggers from `Zone::Command` (Eminence, Oloro, etc.).
    pub fn trigger_works_in_command_zone(&self) -> bool {
        if matches!(self.intervening_if(), Some(Condition::SourceOnBattlefieldOrCommandZone))
            || matches!(self.trigger_condition(), Some(Condition::SourceOnBattlefieldOrCommandZone))
            || self.trigger().is_some_and(Trigger::works_in_command_zone)
        {
            return true;
        }
        let rule = self.ability_rule();
        rule.contains("Eminence") || rule.to_ascii_lowercase().contains("in the command zone")
    }

    /// Whether a commander's static ability still applies from `Zone::Command` (e.g. Eminence cost reductions).
    /// Requiring the rule text also skips empty-rule duplicates generated for Eminence commanders such as The Ur-Dragon.
    pub fn static_works_in_command_zone(&self) -> bool {
        let rule = self.ability_rule();
        rule.contains("Eminence") || rule.to_ascii_lowercase().contains("in the command zone")
    }

    /// what a stack object of this ability resolves: rule text, effects, targets, whether it asks first
    pub fn on_stack(&self) -> Option<(&str, &[EffectDef], &[TargetDef], bool)> {
        if let Some((rule, effects, targets, optional)) = self.triggered() {
            return Some((rule, effects, targets, optional));
        }
        self.activated().map(|(rule, effects, targets, _, _)| (rule, effects, targets, false))
    }

    /// activated from hand, not the battlefield
    pub fn from_hand(&self) -> bool {
        matches!(
            self,
            AbilityDef::CyclingAbility { .. }
                | AbilityDef::ChannelAbility { .. }
                | AbilityDef::ForecastAbility { .. }
                | AbilityDef::NinjutsuAbility { .. }
                | AbilityDef::GiveManaAbilityAndCastSourceAbility { .. }
        )
    }

    /// activated from your graveyard, not the battlefield
    pub fn from_graveyard(&self) -> bool {
        matches!(self, AbilityDef::GraveyardActivatedAbility { zones, .. } if zones.is_empty())
    }

    pub fn is_enters_tapped(&self) -> bool {
        matches!(self, AbilityDef::EntersBattlefieldTappedAbility { .. })
    }

    /// a modal triggered ability's modes (mode 0 is its own effects and targets); empty if it isn't modal
    pub fn trigger_modes(&self) -> Vec<(&[EffectDef], &[TargetDef])> {
        match self {
            AbilityDef::TriggeredAbility { effects, targets, modes, .. }
            | AbilityDef::HauntAbility { effects, targets, modes, .. }
            | AbilityDef::SimpleActivatedAbility { effects, targets, modes, .. }
            | AbilityDef::ModalSorceryActivatedAbility { effects, targets, modes, .. }
            | AbilityDef::ModalLimitedActivatedAbility { effects, targets, modes, .. }
            | AbilityDef::ExhaustAbility { effects, targets, modes, .. }
                if !modes.is_empty() =>
            {
                let mut all: Vec<(&[EffectDef], &[TargetDef])> = Vec::new();
                if !(effects.is_empty() && targets.is_empty()) {
                    all.push((effects, targets));
                }
                all.extend(modes.iter().map(|m| (&m.effects[..], &m.targets[..])));
                all
            }
            _ => Vec::new(),
        }
    }

    /// how many modes a modal ability chooses
    pub fn mode_count(&self) -> ModeCount {
        match self {
            AbilityDef::TriggeredAbility { mode_count: Some(c), .. }
            | AbilityDef::SimpleActivatedAbility { mode_count: Some(c), .. }
            | AbilityDef::ModalSorceryActivatedAbility { mode_count: Some(c), .. }
            | AbilityDef::ModalLimitedActivatedAbility { mode_count: Some(c), .. } => c.as_ref().clone(),
            _ => ModeCount::default(),
        }
    }

    /// the mana a `{T}: Add …` ability makes
    pub fn mana(&self) -> Option<Mana> {
        match self {
            AbilityDef::WhiteManaAbility { .. } => Some(Mana::of(Color::W, 1)),
            AbilityDef::BlueManaAbility { .. } => Some(Mana::of(Color::U, 1)),
            AbilityDef::BlackManaAbility { .. } => Some(Mana::of(Color::B, 1)),
            AbilityDef::RedManaAbility { .. } => Some(Mana::of(Color::R, 1)),
            AbilityDef::GreenManaAbility { .. } => Some(Mana::of(Color::G, 1)),
            AbilityDef::ColorlessManaAbility { amount, .. } => Some(Mana { colorless: *amount, ..Mana::default() }),
            AbilityDef::ColoredManaAbility { color, amount, .. }
            | AbilityDef::HandManaAbility { color, amount, .. } => Some(Mana::of(*color, *amount)),
            AbilityDef::ManaAbilityWithRider { color: Some(c), amount, .. } => Some(Mana::of(*c, *amount)),
            AbilityDef::ManaAbilityWithRider { color: None, amount, .. } => {
                Some(Mana { colorless: *amount, ..Mana::default() })
            }
            // at least one, as far as this can tell (the game counts the rest)
            AbilityDef::DynamicManaAbility { color: None, .. } => Some(Mana { colorless: 1, ..Mana::default() }),
            AbilityDef::DynamicManaAbility { color: Some(c), .. } => Some(Mana::of(*c, 1)),
            // (the game picks which as it lists the sources)
            AbilityDef::ConditionalColorManaAbility { otherwise, otherwise_amount, .. } => {
                Some(Mana::of(*otherwise, *otherwise_amount))
            }
            AbilityDef::ConditionalColorlessManaAbility { otherwise_amount, .. } => {
                Some(Mana { colorless: *otherwise_amount, ..Mana::default() })
            }
            // one of each: whichever is needed
            AbilityDef::AnyColorManaAbility { amount, .. }
            | AbilityDef::GraveyardAnyColorManaAbility { amount, .. } => {
                Some(Mana { colored: [*amount; 5], ..Mana::default() })
            }
            AbilityDef::ActivateIfConditionManaAbility { color, .. } => Some(Mana::of(*color, 1)),
            AbilityDef::ActivateIfConditionAnyColorManaAbility { amount, .. } => {
                Some(Mana { colored: [*amount; 5], ..Mana::default() })
            }
            // counted by the game (devotion)
            AbilityDef::NykthosShrineToNyxManaAbility { .. } => Some(Mana { colored: [1; 5], ..Mana::default() }),
            // no commander: no mana
            AbilityDef::CommanderColorIdentityManaAbility { .. } => Some(Mana::default()),
            // counted by the game (the colors among them)
            AbilityDef::AnyColorPermanentTypesManaAbility { .. }
            | AbilityDef::AnyColorGraveyardCardsManaAbility { .. } => Some(Mana { colored: [1; 5], ..Mana::default() }),
            // (counted by the game, what the lands could make)
            AbilityDef::AnyColorLandsProduceManaAbility { .. } => Some(Mana { colored: [1; 5], ..Mana::default() }),
            AbilityDef::ConditionalManaAbility { mana: Some(m), .. } => Some(*m),
            // (counted by the game, the colors among them)
            AbilityDef::AddEachControlledColorManaAbility { .. } => Some(Mana { colored: [1; 5], ..Mana::default() }),
            AbilityDef::ManaAbility { make, .. } | AbilityDef::ExhaustManaAbility { make, .. } => Some(match make {
                ManaMake::Fixed { mana } => *mana,
                // (counted by the game, `mana_sources_with_kinds`)
                ManaMake::AnyOneColor { .. } | ManaMake::TwoDifferent => Mana { colored: [1; 5], ..Mana::default() },
                ManaMake::Combination { colors, .. } | ManaMake::OneOf { colors } => {
                    let mut m = Mana::default();
                    for c in colors {
                        m.colored[c.index()] = 1;
                    }
                    m
                }
                ManaMake::ChoosePlayer { any_color: true } => Mana { colored: [1; 5], ..Mana::default() },
                ManaMake::ChoosePlayer { any_color: false } => Mana { colorless: 1, ..Mana::default() },
                ManaMake::EachPlayer { colored, colorless } => Mana { colored: *colored, colorless: *colorless },
                ManaMake::DoublePool => Mana::default(),
                ManaMake::FoodChain | ManaMake::JeweledAmulet => Mana { colored: [1; 5], ..Mana::default() },
                ManaMake::RhysticCave => Mana::default(),
                ManaMake::RedshiftPower => Mana { colored: [1; 5], ..Mana::default() },
                ManaMake::BenthicExplorers => Mana { colored: [1; 5], colorless: 1 },
                ManaMake::IceCauldron => Mana { colored: [1; 5], colorless: 1 },
                ManaMake::TazriCreatureColors => Mana { colored: [1; 5], colorless: 0 },
            }),
            AbilityDef::ConditionalManaAbility { colorless: true, amount, .. } => {
                Some(Mana { colorless: *amount, ..Mana::default() })
            }
            AbilityDef::ConditionalManaAbility { color: Some(c), amount, .. } => Some(Mana::of(*c, *amount)),
            AbilityDef::ConditionalManaAbility { color: None, amount, .. } => {
                Some(Mana { colored: [*amount; 5], ..Mana::default() })
            }
            // (counted by the game: its handler's `getNetMana`, `mana_sources_with_kinds`)
            AbilityDef::CardManaAbility { .. } => Some(Mana { colored: [1; 5], ..Mana::default() }),
            _ => None,
        }
    }

    /// what `ManaUtil.tryToAutoPay` sees in a mana ability
    pub fn mana_kind(&self) -> ManaKind {
        match self {
            // "two mana of any one color" is a `SimpleManaAbility` with an `AddManaOfAnyColorEffect` (Gift of Paradise)
            AbilityDef::AnyColorManaAbility { amount, cost, effects, no_tap, .. }
                if *amount != 1
                    || !effects.is_empty()
                    || usize::from(!*no_tap)
                        + cost.iter().filter(|c| !matches!(c, CostDef::ManaCost { .. })).count()
                        > 1 =>
            {
                ManaKind::Other
            }
            AbilityDef::AnyColorManaAbility { .. } => ManaKind::AnyColor,
            AbilityDef::WhiteManaAbility { effects, cost }
            | AbilityDef::BlueManaAbility { effects, cost }
            | AbilityDef::BlackManaAbility { effects, cost }
            | AbilityDef::RedManaAbility { effects, cost }
            | AbilityDef::GreenManaAbility { effects, cost }
                if !effects.is_empty() || cost.iter().any(|c| !matches!(c, CostDef::ManaCost { .. })) =>
            {
                ManaKind::Other
            }
            AbilityDef::ActivateIfConditionManaAbility { .. }
            | AbilityDef::ActivateIfConditionAnyColorManaAbility { .. }
            | AbilityDef::NykthosShrineToNyxManaAbility { .. }
            | AbilityDef::CommanderColorIdentityManaAbility { .. }
            | AbilityDef::AnyColorPermanentTypesManaAbility { .. }
            | AbilityDef::AnyColorGraveyardCardsManaAbility { .. }
            | AbilityDef::AnyColorLandsProduceManaAbility { .. }
            | AbilityDef::ConditionalManaAbility { .. }
            | AbilityDef::ConditionalColorManaAbility { .. }
            | AbilityDef::ConditionalColorlessManaAbility { .. }
            | AbilityDef::ManaAbility { .. }
            | AbilityDef::ExhaustManaAbility { .. }
            | AbilityDef::GraveyardAnyColorManaAbility { .. }
            | AbilityDef::CardManaAbility { .. }
            | AbilityDef::AddEachControlledColorManaAbility { .. }
            | AbilityDef::DynamicManaAbility { .. }
            | AbilityDef::HandManaAbility { .. }
            | AbilityDef::ManaAbilityWithRider { .. } => ManaKind::Other,
            // a `BasicManaAbility` makes one mana; "{T}: Add {G}{G}" or a `SimpleManaAbility` with a cost isn't one
            AbilityDef::ColoredManaAbility { amount, simple, cost, .. }
                if *amount != 1 || *simple || !cost.is_empty() =>
            {
                ManaKind::Other
            }
            // `SimpleManaAbility`s with a `ConditionalManaEffect` (Ugin's Labyrinth, Gemstone Caverns), a cost, or {C}{C}
            AbilityDef::ColorlessManaAbility { amount, two_if_exiled, any_color_with, cost, .. }
                if *amount != 1 || *two_if_exiled || any_color_with.is_some() || !cost.is_empty() =>
            {
                ManaKind::Other
            }
            _ => ManaKind::Basic,
        }
    }

    /// whether activating this mana ability taps its source
    pub fn taps_source(&self) -> bool {
        if self.mana_costs().iter().any(|c| matches!(c, CostDef::TapSourceCost)) {
            return true;
        }
        !matches!(
            self,
            AbilityDef::ColoredManaAbility { no_tap: true, .. }
                | AbilityDef::HandManaAbility { .. }
                | AbilityDef::GraveyardAnyColorManaAbility { .. }
                | AbilityDef::ExhaustManaAbility { no_tap: true, .. }
                | AbilityDef::ColorlessManaAbility { no_tap: true, .. }
                | AbilityDef::AnyColorManaAbility { no_tap: true, .. }
                | AbilityDef::DynamicManaAbility { no_tap: true, .. }
                | AbilityDef::ManaAbility { no_tap: true, .. }
                | AbilityDef::CardManaAbility { no_tap: true, .. }
                | AbilityDef::ConditionalManaAbility { no_tap: true, .. }
        )
    }

    /// the mana a mana ability's cost asks for (Castle Garenbrig's {2}{G}{G}; not Nykthos's, paid its own way)
    pub fn mana_ability_mana_cost(&self) -> Option<&str> {
        if matches!(self, AbilityDef::NykthosShrineToNyxManaAbility { .. }) {
            return None;
        }
        // (a {0} is nothing to pay: Vivi Ornitier's mana is counted as a free ability's)
        self.mana_costs().iter().find_map(|c| match c {
            CostDef::ManaCost { cost } if cost != "{0}" => Some(cost.as_str()),
            _ => None,
        })
    }

    /// a mana ability's costs besides tapping it
    pub fn mana_costs(&self) -> &[CostDef] {
        match self {
            AbilityDef::AnyColorManaAbility { cost, .. }
            | AbilityDef::CommanderColorIdentityManaAbility { cost, .. }
            | AbilityDef::WhiteManaAbility { cost, .. }
            | AbilityDef::BlueManaAbility { cost, .. }
            | AbilityDef::BlackManaAbility { cost, .. }
            | AbilityDef::RedManaAbility { cost, .. }
            | AbilityDef::GreenManaAbility { cost, .. }
            | AbilityDef::ColorlessManaAbility { cost, .. }
            | AbilityDef::ColoredManaAbility { cost, .. }
            | AbilityDef::HandManaAbility { cost, .. }
            | AbilityDef::GraveyardAnyColorManaAbility { cost, .. }
            | AbilityDef::ExhaustManaAbility { cost, .. }
            | AbilityDef::ManaAbilityWithRider { cost, .. }
            | AbilityDef::ConditionalManaAbility { cost, .. }
            | AbilityDef::DynamicManaAbility { cost, .. }
            | AbilityDef::ManaAbility { cost, .. }
            | AbilityDef::CardManaAbility { cost, .. }
            | AbilityDef::AnyColorLandsProduceManaAbility { cost, .. }
            | AbilityDef::ActivateIfConditionAnyColorManaAbility { cost, .. }
            | AbilityDef::NykthosShrineToNyxManaAbility { cost, .. } => cost,
            _ => &[],
        }
    }

    /// a mana ability's "activate only if"
    pub fn mana_condition(&self) -> Option<&Condition> {
        match self {
            AbilityDef::ActivateIfConditionManaAbility { condition, .. }
            | AbilityDef::ActivateIfConditionAnyColorManaAbility { condition, .. } => Some(condition),
            AbilityDef::ManaAbility { condition, .. }
            | AbilityDef::ConditionalManaAbility { condition, .. }
            | AbilityDef::DynamicManaAbility { condition, .. } => condition.as_ref(),
            _ => None,
        }
    }

    /// what a mana ability does besides making mana
    pub fn mana_effects(&self) -> &[EffectDef] {
        match self {
            AbilityDef::WhiteManaAbility { effects, .. }
            | AbilityDef::BlueManaAbility { effects, .. }
            | AbilityDef::BlackManaAbility { effects, .. }
            | AbilityDef::RedManaAbility { effects, .. }
            | AbilityDef::GreenManaAbility { effects, .. }
            | AbilityDef::ColorlessManaAbility { effects, .. }
            | AbilityDef::ColoredManaAbility { effects, .. }
            | AbilityDef::CardManaAbility { effects, .. }
            | AbilityDef::ManaAbility { effects, .. }
            | AbilityDef::AnyColorManaAbility { effects, .. } => effects,
            _ => &[],
        }
    }
}

/// A dungeon's room (`DungeonRoom`): its name and the rooms it leads to, by their index in the dungeon's rooms
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RoomDef {
    pub name: String,
    #[serde(default)]
    pub next: Vec<usize>,
}

/// A dungeon a player ventures into (`mage.game.command.dungeons`): put into the command zone as an object whose
/// abilities are its rooms' "when you enter this room" triggers, in its rooms' order
#[derive(Clone, Debug)]
pub struct DungeonDef {
    pub def: Arc<CardDef>,
    pub rooms: Vec<RoomDef>,
}

#[derive(Deserialize)]
struct DungeonRooms {
    rooms: Vec<RoomDef>,
}

/// The dungeons `rust/tools/transpile.py` wrote (`cards/dungeons.json`), in `Dungeon.dungeonNames`' choice order
pub fn dungeons() -> &'static [DungeonDef] {
    static DUNGEONS: std::sync::OnceLock<Vec<DungeonDef>> = std::sync::OnceLock::new();
    DUNGEONS.get_or_init(|| {
        let raw: Vec<serde_json::Value> = serde_json::from_str(crate::DUNGEONS_JSON).unwrap_or_default();
        raw.into_iter()
            .filter_map(|v| {
                let rooms: DungeonRooms = serde_json::from_value(v.clone()).ok()?;
                let json: CardJson = serde_json::from_value(v).ok()?;
                let def = CardDef::from_json(json).ok()?;
                Some(DungeonDef { def: Arc::new(def), rooms: rooms.rooms })
            })
            .collect()
    })
}

/// The Undercity dungeon (`UndercityDungeon`), entered only when venturing with the initiative.
pub fn undercity() -> &'static DungeonDef {
    static UNDERCITY: std::sync::OnceLock<DungeonDef> = std::sync::OnceLock::new();
    UNDERCITY.get_or_init(|| {
        let json = r#"{
            "name": "Undercity",
            "types": [],
            "rooms": [
                {"name": "Secret Entrance", "next": [1, 2]},
                {"name": "Forge", "next": [3, 4]},
                {"name": "Lost Well", "next": [4, 5]},
                {"name": "Trap!", "next": [6]},
                {"name": "Arena", "next": [6, 7]},
                {"name": "Stash", "next": [7]},
                {"name": "Archives", "next": [8]},
                {"name": "Catacombs", "next": [8]},
                {"name": "Throne of the Dead Three", "next": []}
            ],
            "abilities": [
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 0}, "optional": false, "rule": "When you enter this room, search your library for a basic land card, reveal it, put it into your hand, then shuffle. <i>(Secret Entrance)</i>", "effects": [{"class": "SearchLibraryEffect", "filter": [{"p": "type", "t": "LAND"}, {"p": "supertype", "s": "BASIC"}], "to": "HAND"}]},
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 1}, "optional": false, "rule": "When you enter this room, put two +1/+1 counters on target creature. <i>(Forge)</i>", "effects": [{"class": "AddCountersTargetEffect", "counter": {"name": "+1/+1", "amount": 2}}], "targets": [{"class": "TargetPermanent", "filter": [{"p": "type", "t": "CREATURE"}]}]},
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 2}, "optional": false, "rule": "When you enter this room, scry 2. <i>(Lost Well)</i>", "effects": [{"class": "ScryEffect", "amount": 2}]},
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 3}, "optional": false, "rule": "When you enter this room, target player loses 5 life. <i>(Trap!)</i>", "effects": [{"class": "LoseLifeTargetEffect", "amount": 5}], "targets": [{"class": "TargetPlayer"}]},
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 4}, "optional": false, "rule": "When you enter this room, goad target creature. <i>(Until your next turn, that creature attacks each combat if able and attacks a player other than you if able.)</i> <i>(Arena)</i>", "effects": [{"class": "GoadTargetEffect"}], "targets": [{"class": "TargetPermanent", "filter": [{"p": "type", "t": "CREATURE"}]}]},
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 5}, "optional": false, "rule": "When you enter this room, create a Treasure token. <i>(Stash)</i>", "effects": [{"class": "CreateTokenEffect", "amount": 1, "token": {"name": "Treasure Token", "class": "TreasureToken", "types": ["ARTIFACT"], "subtypes": ["Treasure"], "colors": [], "abilities": [{"class": "AnyColorManaAbility", "cost": [{"class": "SacrificeSourceCost"}], "rule": "{T}, Sacrifice this artifact: Add one mana of any color."}]}}]},
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 6}, "optional": false, "rule": "When you enter this room, draw a card. <i>(Archives)</i>", "effects": [{"class": "DrawCardSourceControllerEffect", "amount": 1}]},
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 7}, "optional": false, "rule": "When you enter this room, create a 4/1 black Skeleton creature token with menace. <i>(Catacombs)</i>", "effects": [{"class": "CreateTokenEffect", "amount": 1, "token": {"name": "Skeleton Token", "class": "SkeletonMenaceToken", "types": ["CREATURE"], "subtypes": ["Skeleton"], "colors": ["B"], "power": 4, "toughness": 1, "abilities": [{"class": "MenaceAbility"}]}}]},
                {"class": "TriggeredAbility", "on": {"e": "room_entered", "room": 8}, "optional": false, "rule": "When you enter this room, Reveal the top ten cards of your library. Put a creature card from among them onto the battlefield with three +1/+1 counters on it. It gains hexproof until your next turn. Then shuffle. <i>(Throne of the Dead Three)</i>", "effects": [{"class": "ThroneOfTheDeadThreeEffect"}]}
            ]
        }"#;
        #[derive(Deserialize)]
        struct Rooms {
            rooms: Vec<RoomDef>,
        }
        let rooms: Rooms = serde_json::from_str(json).expect("undercity rooms");
        let card: CardJson = serde_json::from_str(json).expect("undercity card");
        let def = CardDef::from_json(card).expect("undercity def");
        DungeonDef { def: Arc::new(def), rooms: rooms.rooms }
    })
}

/// The dungeon of this name
pub fn dungeon(name: &str) -> Option<&'static DungeonDef> {
    if name == "Undercity" {
        return Some(undercity());
    }
    dungeons().iter().find(|d| d.def.name == name)
}

/// A card as written by the transpiler.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CardJson {
    pub name: String,
    #[serde(default)]
    pub cost: String,
    pub types: Vec<CardType>,
    #[serde(default)]
    pub subtypes: Vec<String>,
    #[serde(default)]
    pub supertypes: Vec<String>,
    /// colors set by the card (a land's are none); when absent, the cost's
    #[serde(default)]
    pub colors: Option<Vec<Color>>,
    #[serde(default)]
    pub power: Option<i32>,
    #[serde(default)]
    pub toughness: Option<i32>,
    #[serde(default)]
    pub abilities: Vec<AbilityDef>,
    #[serde(default)]
    pub spell: Option<SpellDef>,
    /// a planeswalker's starting loyalty
    #[serde(default)]
    pub loyalty: Option<i32>,
    /// a battle's starting defense
    #[serde(default)]
    pub defense: Option<i32>,
    /// an adventurer card's adventure: its own name, types, cost and spell
    #[serde(default)]
    pub adventure: Option<Box<CardJson>>,
    /// a modal double-faced card's back face
    #[serde(default)]
    pub back: Option<Box<CardJson>>,
    /// a transforming double-faced card's back face
    #[serde(default)]
    pub transform_back: Option<Box<CardJson>>,
    /// an omen card's spell (its `adventure`)
    #[serde(default)]
    pub omen: bool,
    /// an aftermath split card: its `room` halves are spells, the right one cast only from the graveyard
    #[serde(default)]
    pub aftermath: bool,
    /// a fused split card: its `room` halves may also be cast together from hand
    #[serde(default)]
    pub fused: bool,
    /// a preparation card's prepare spell (`PrepareCard`)
    #[serde(default)]
    pub prepare: Option<Box<CardJson>>,
    /// a Room's halves, left then right (`RoomCard`)
    #[serde(default)]
    pub room: Vec<CardJson>,
    /// the set of the printing a deck gets by name
    #[serde(default)]
    pub set: String,
    #[serde(default)]
    pub hints: Vec<HintDef>,
    /// the index of the ability each hint is of, in its abilities
    #[serde(default)]
    pub hint_abilities: Vec<usize>,
    /// changeling: every creature type, in every zone (`ChangelingAbility`)
    #[serde(default)]
    pub all_creature_types: bool,
}

/// A hint an ability adds to a card's rules in a view (`mage.abilities.hint`), in the order of its abilities.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "h", rename_all = "snake_case")]
pub enum HintDef {
    /// `ConditionHint`: the true or false text, with a good or bad icon and a color
    Condition {
        condition: Condition,
        #[serde(default)]
        icons: bool,
        #[serde(default, rename = "trueText")]
        true_text: Option<String>,
        #[serde(default, rename = "falseText")]
        false_text: Option<String>,
        #[serde(default, rename = "trueColor")]
        true_color: Option<String>,
        #[serde(default, rename = "falseColor")]
        false_color: Option<String>,
    },
    /// `ValueHint`: "name: value"
    Value {
        #[serde(default)]
        name: String,
        value: Value,
    },
    /// a hint class of its own (`CanPlayAdditionalLandsHint`, `DayNightHint`…)
    Named { name: String },
    /// one the transpiler doesn't know: shows nothing
    Unknown {
        #[serde(default)]
        of: String,
        #[serde(default)]
        why: String,
    },
}

/// Subtypes that aren't creature types (`SubType`'s other `SubTypeSet`s), for "every creature type"
pub const NON_CREATURE_TYPES: &[&str] = &[
    "Adventure",
    "Arcane",
    "Lesson",
    "Omen",
    "Trap",
    "Vengeance",
    "Siege",
    "Forest",
    "Island",
    "Mountain",
    "Plains",
    "Swamp",
    "Cave",
    "Desert",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
    "Aura",
    "Background",
    "Cartouche",
    "Case",
    "Class",
    "Curse",
    "Plan",
    "Role",
    "Room",
    "Rune",
    "Saga",
    "Shard",
    "Shrine",
    "Attraction",
    "Blood",
    "Bobblehead",
    "Book",
    "Clue",
    "Communicator",
    "Contraption",
    "Equipment",
    "Food",
    "Fortification",
    "Gold",
    "Heartwood",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Powerstone",
    "Spacecraft",
    "Stone",
    "Treasure",
    "Vehicle",
    "Vibranium",
    "Ajani",
    "Aminatou",
    "Angrath",
    "Arlinn",
    "Arzakon",
    "Ashiok",
    "Aurra",
    "Bahamut",
    "Basri",
    "Bolas",
    "Calix",
    "Chandra",
    "Comet",
    "Dack",
    "Dakkon",
    "Daretti",
    "Davriel",
    "Dellian",
    "Dihada",
    "Domri",
    "Dooku",
    "Dovin",
    "Dyfed",
    "Ellywick",
    "Elminster",
    "Elspeth",
    "Estrid",
    "Feroz",
    "Freyalise",
    "Garruk",
    "Gideon",
    "Greensleeves",
    "Grist",
    "Guff",
    "Huatli",
    "Inzerva",
    "Jace",
    "Jared",
    "Jaya",
    "Jeska",
    "Kaito",
    "Karn",
    "Kasmina",
    "Kaya",
    "Kiora",
    "Koth",
    "Liliana",
    "Lolth",
    "Luke",
    "Lukka",
    "Minsc",
    "Mordenkainen",
    "Nahiri",
    "Narset",
    "Niko",
    "Nissa",
    "Nixilis",
    "Obi-Wan",
    "Oko",
    "Quintorius",
    "Ral",
    "Rey",
    "Rowan",
    "Saheeli",
    "Samut",
    "Sarkhan",
    "Serra",
    "Sidious",
    "Sifa",
    "Sivitri",
    "Snoke",
    "Sorin",
    "Szat",
    "Tamiyo",
    "Tasha",
    "Teferi",
    "Teyo",
    "Tezzeret",
    "Tibalt",
    "Tyvar",
    "Ugin",
    "Urza",
    "Venser",
    "Vivien",
    "Vraska",
    "Vronos",
    "Will",
    "Windgrace",
    "Worzel",
    "Wrenn",
    "Xenagos",
    "Yanggu",
    "Yanling",
    "Yoda",
    "Zariel",
];

/// A card's printed characteristics and abilities, shared by every copy of it and never changed.
#[derive(Clone, Debug, PartialEq)]
pub struct CardDef {
    pub name: String,
    /// the set of the printing a deck gets by name (the tokens it makes look for images there)
    pub set: String,
    pub cost: ManaCost,
    pub types: Vec<CardType>,
    pub subtypes: Vec<String>,
    pub supertypes: Vec<String>,
    pub colors: Vec<Color>,
    pub power: i32,
    pub toughness: i32,
    pub abilities: Vec<AbilityDef>,
    pub spell: SpellDef,
    pub loyalty: Option<i32>,
    pub defense: Option<i32>,
    /// every creature type (changeling, Mutavault)
    pub all_creature_types: bool,
    /// an adventurer card's adventure, cast instead of the card from hand (`AdventureCard`)
    pub adventure: Option<Arc<CardDef>>,
    /// a modal double-faced card's back face, played instead of the front (`ModalDoubleFacedCard`)
    pub back: Option<Arc<CardDef>>,
    /// a transforming double-faced card's back face, what the permanent transforms into
    /// (`TransformingDoubleFacedCard`)
    pub transform_back: Option<Arc<CardDef>>,
    /// an omen card's spell: once it resolves, the card is shuffled into its owner's library (`OmenCard`)
    pub omen: bool,
    /// an aftermath split card (`SplitCard`, `SPLIT_AFTERMATH`): its `room` halves are spells, the left cast from
    /// hand, the right only from the graveyard and then exiled
    pub aftermath: bool,
    /// a fused split card (`SPLIT_FUSED`): from hand, its `room` halves may also be cast as one spell, both halves'
    /// mana paid first, then the left half's targets and the right's, and each half resolving in turn
    pub fused: bool,
    /// a preparation card's prepare spell: what a prepared copy of it is (`PrepareCard`)
    pub prepare: Option<Arc<CardDef>>,
    /// a Room's halves, left then right: each cast as a spell, and unlocked as a door on the battlefield (`RoomCard`)
    pub room: Vec<Arc<CardDef>>,
    /// cast for an alternative cost (cleave, blitz, flashback…): the printed cost, which still gives the mana value
    pub printed_cost: Option<ManaCost>,
    /// the hints its abilities add to its rules in a view (`Ability.getHints`)
    pub hints: Vec<HintDef>,
    /// the index of the ability each hint is of (an ability's view on the stack shows its own)
    pub hint_abilities: Vec<usize>,
}

impl CardDef {
    /// Drops its power/toughness-defining abilities (layer 7a), as a copy "except it's N/N" does (707.9d,
    /// `MageObjectImpl.removePTCDA`)
    pub fn remove_pt_cda(&mut self) {
        let cda = |a: &AbilityDef| {
            matches!(a, AbilityDef::SimpleStaticAbility { effects, .. } if effects.iter().any(|e| matches!(e,
                EffectDef::SetBasePowerSourceEffect { .. }
                    | EffectDef::SetBasePowerToughnessPlusOneSourceEffect { .. }
                    | EffectDef::SetBasePowerToughnessAmountSourceEffect { .. }
                    | EffectDef::SetBasePowerToughnessSourceEffect { .. })))
        };
        let removed: Vec<usize> = (0..self.abilities.len()).filter(|i| cda(&self.abilities[*i])).collect();
        if removed.is_empty() {
            return;
        }
        // the hints go with their abilities, and the others' indices close up
        let mut hints = Vec::new();
        let mut of = Vec::new();
        for (i, h) in self.hints.iter().enumerate() {
            match self.hint_abilities.get(i).copied() {
                Some(k) if removed.contains(&k) => continue,
                Some(k) => of.push(k - removed.iter().filter(|r| **r < k).count()),
                None => {}
            }
            hints.push(h.clone());
        }
        self.hints = hints;
        self.hint_abilities = of;
        self.abilities.retain(|a| !cda(a));
    }

    /// The printed mana cost (not an alternative cost it's being cast for)
    pub fn printed(&self) -> &ManaCost {
        self.printed_cost.as_ref().unwrap_or(&self.cost)
    }

    /// The mana value, from the printed cost
    pub fn mana_value(&self) -> u32 {
        self.printed().mana_value()
    }

    pub fn from_json(mut json: CardJson) -> Result<CardDef, String> {
        // a card's other faces and its adventure are printed in its set (their tokens look for its images)
        for face in
            [&mut json.adventure, &mut json.back, &mut json.transform_back, &mut json.prepare].into_iter().flatten()
        {
            if face.set.is_empty() {
                face.set = json.set.clone();
            }
        }
        let mut cost = ManaCost::parse(&json.cost)?;
        cost.unpayable = json.cost.trim().is_empty();
        let colors = json.colors.unwrap_or_else(|| cost.colors());
        Ok(CardDef {
            set: json.set,
            name: json.name,
            colors,
            cost,
            types: json.types,
            // an omen card's spell is an Omen (`OmenCard`'s spell subtype)
            subtypes: if json.omen {
                json.subtypes.into_iter().chain(["Omen".to_string()]).collect()
            } else {
                json.subtypes
            },
            supertypes: json.supertypes,
            power: json.power.unwrap_or(0),
            toughness: json.toughness.unwrap_or(0),
            loyalty: json.loyalty,
            defense: json.defense,
            all_creature_types: json.all_creature_types,
            abilities: json.abilities,
            spell: json.spell.unwrap_or_default(),
            adventure: match json.adventure {
                Some(a) => Some(Arc::new(CardDef::from_json(*a)?)),
                None => None,
            },
            back: match json.back {
                Some(a) => Some(Arc::new(CardDef::from_json(*a)?)),
                None => None,
            },
            transform_back: match json.transform_back {
                Some(a) => Some(Arc::new(CardDef::from_json(*a)?)),
                None => None,
            },
            omen: json.omen,
            aftermath: json.aftermath,
            fused: json.fused,
            prepare: match json.prepare {
                Some(a) => {
                    let mut def = CardDef::from_json(*a)?;
                    if !def.abilities.contains(&AbilityDef::SpellAbility) {
                        def.abilities.insert(0, AbilityDef::SpellAbility);
                    }
                    Some(Arc::new(def))
                }
                None => None,
            },
            room: json.room.into_iter().map(|h| CardDef::from_json(h).map(Arc::new)).collect::<Result<_, _>>()?,
            printed_cost: None,
            hints: json.hints,
            hint_abilities: json.hint_abilities,
        })
    }

    pub fn is(&self, t: CardType) -> bool {
        self.types.contains(&t)
    }

    /// Whether the card's name answers a "choose a card name" question (`ChooseACardNameEffect.TypeOfName`), by the
    /// question's message; none when the message isn't one
    pub fn fits_name_question(&self, message: &str) -> Option<bool> {
        let land = self.is(CardType::Land);
        let basic_land = land && self.supertypes.iter().any(|s| s.eq_ignore_ascii_case("BASIC"));
        Some(match message {
            "Card name" | "Choose a card name" => true,
            "Land card name" | "Choose a land card name" => land,
            "Choose a card name other than a basic land card name" => !basic_land,
            "Choose a nonbasic land card name" => land && !basic_land,
            "Choose a nonartifact, nonland card name" => !land && !self.is(CardType::Artifact),
            "Choose a nonland and non creature name" => !land && !self.is(CardType::Creature),
            "Choose a nonland card name" => !land,
            "Choose a creature card name" => self.is(CardType::Creature),
            "Choose an artifact card name" => self.is(CardType::Artifact),
            _ => return None,
        })
    }

    pub fn has(&self, ability: &AbilityDef) -> bool {
        self.abilities.contains(ability)
    }

    pub fn has_subtype(&self, s: &str) -> bool {
        self.subtypes.iter().any(|x| x == s)
    }

    /// The card cast with its flashback cost, if it has flashback
    pub fn flashback(&self) -> Option<CardDef> {
        // an aftermath card's right half
        if self.aftermath {
            return self.room.get(1).map(|h| (**h).clone());
        }
        self.abilities.iter().find_map(|a| match a {
            AbilityDef::FlashbackAbility { cost, costs, .. } => {
                let mut spell = self.spell.clone();
                spell.costs.extend(costs.iter().cloned());
                Some(CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    spell,
                    ..self.clone()
                })
            }
            AbilityDef::HarmonizeAbility { cost, .. } => {
                let mut spell = self.spell.clone();
                spell.costs.push(CostDef::HarmonizeCost);
                Some(CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    spell,
                    ..self.clone()
                })
            }
            _ => None,
        })
    }

    /// Plot: its ability index and plot cost
    pub fn plot(&self) -> Option<(usize, ManaCost)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::PlotAbility { cost, .. } => Some((k, ManaCost::parse(cost).ok()?)),
            _ => None,
        })
    }

    /// Suspend: its ability index, time counters and cost
    pub fn suspend(&self) -> Option<(usize, i32, ManaCost)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::SuspendAbility { time, cost, .. } => Some((k, *time, ManaCost::parse(cost).ok()?)),
            _ => None,
        })
    }

    /// Foretell: its ability index, and the card with its foretell cost
    pub fn foretold(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::ForetellAbility { cost, .. } => Some((
                k,
                CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    ..self.clone()
                },
            )),
            _ => None,
        })
    }

    /// The card cast with its escape cost, if it has escape
    /// The card cast for its mayhem cost
    pub fn mayhem(&self) -> Option<CardDef> {
        self.abilities.iter().find_map(|a| match a {
            AbilityDef::MayhemAbility { cost, effects, .. } => {
                let mut spell = self.spell.clone();
                if !effects.is_empty() {
                    spell.effects = effects.clone();
                }
                Some(CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    spell,
                    ..self.clone()
                })
            }
            _ => None,
        })
    }

    pub fn escape(&self) -> Option<CardDef> {
        self.abilities.iter().find_map(|a| match a {
            AbilityDef::EscapeAbility { cost, exile, extra_costs, .. } => {
                let mut spell = self.spell.clone();
                spell.costs.extend(extra_costs.iter().cloned());
                spell.costs.push(CostDef::ExileFromGraveCost { amount: *exile, filter: Filter(vec![Pred::Another]) });
                Some(CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    spell,
                    ..self.clone()
                })
            }
            _ => None,
        })
    }

    pub fn retrace(&self) -> Option<CardDef> {
        self.abilities.iter().find_map(|a| match a {
            AbilityDef::RetraceAbility { .. } => {
                let mut spell = self.spell.clone();
                spell.costs.push(CostDef::DiscardCardCost {
                    filter: Filter(vec![Pred::Type { t: CardType::Land }]),
                    amount: 1,
                    different_names: false,
                    random: false,
                });
                Some(CardDef { spell, ..self.clone() })
            }
            _ => None,
        })
    }

    /// Disturb: its ability index, and the back face cast for its disturb cost
    pub fn disturb(&self) -> Option<(usize, CardDef)> {
        let back = self.transform_back.as_ref()?;
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::DisturbAbility { cost, back_targets, back_effects, .. } => {
                let mut spell = back.spell.clone();
                if let Some(n) = back_targets {
                    spell.targets.truncate(*n);
                }
                if let Some(n) = back_effects {
                    spell.effects.truncate(*n);
                }
                Some((
                    k,
                    CardDef {
                        cost: ManaCost::parse(cost).ok()?,
                        printed_cost: Some(back.printed().clone()),
                        spell,
                        ..(**back).clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// More Than Meets the Eye: its ability index, and the back face cast converted from hand
    pub fn more_than_meets_the_eye(&self) -> Option<(usize, CardDef)> {
        let back = self.transform_back.as_ref()?;
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::MoreThanMeetsTheEyeAbility { cost, .. } => Some((
                k,
                CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(back.printed().clone()),
                    spell: back.spell.clone(),
                    ..(**back).clone()
                },
            )),
            _ => None,
        })
    }

    /// Sneak: its ability index, and the card cast for its sneak cost (and an unblocked attacker returned)
    pub fn sneak(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::SneakAbility { cost, spell_effects, spell_targets, no_modes, .. } => {
                let mut spell = self.spell.clone();
                if *no_modes {
                    spell.modes.clear();
                    spell.min_modes = 1;
                    spell.max_modes = 1;
                }
                if let Some(n) = spell_effects {
                    spell.effects.truncate(*n);
                }
                if let Some(n) = spell_targets {
                    spell.targets.truncate(*n);
                }
                spell.costs.push(CostDef::ReturnAttackerToHandTargetCost);
                Some((
                    k,
                    CardDef {
                        cost: ManaCost::parse(cost).ok()?,
                        printed_cost: Some(self.printed().clone()),
                        spell,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// Web-slinging: its ability index, and the card cast for its web-slinging cost, returning a tapped creature
    pub fn web_slinging(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::WebSlingingAbility { cost, spell_effects, spell_targets, .. } => {
                let mut spell = self.spell.clone();
                if let Some(n) = spell_effects {
                    spell.effects.truncate(*n);
                }
                if let Some(n) = spell_targets {
                    spell.targets.truncate(*n);
                }
                spell.costs.push(CostDef::ReturnToHandChosenControlledPermanentCost {
                    filter: Filter(vec![
                        Pred::Type { t: CardType::Creature },
                        Pred::Controller { who: "you".into() },
                        Pred::Tapped { v: true },
                    ]),
                    amount: 1,
                });
                Some((
                    k,
                    CardDef {
                        cost: ManaCost::parse(cost).ok()?,
                        printed_cost: Some(self.printed().clone()),
                        spell,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// Awaken: its ability index, and the card cast for its awaken cost, with the land target and the awaken effect
    pub fn awaken(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::AwakenAbility { amount, cost, spell_effects, spell_targets, .. } => {
                let mut spell = self.spell.clone();
                if let Some(n) = spell_effects {
                    spell.effects.truncate(*n);
                }
                if let Some(n) = spell_targets {
                    spell.targets.truncate(*n);
                }
                spell.targets.push(TargetDef::TargetPermanent {
                    filter: Filter(vec![Pred::Type { t: CardType::Land }, Pred::Controller { who: "you".into() }]),
                    min: 1,
                    max: 1,
                    distribute: None,
                    x_count: false,
                    count: None,
                });
                spell.effects.push(EffectDef::AwakenEffect { amount: *amount });
                Some((
                    k,
                    CardDef {
                        cost: ManaCost::parse(cost).ok()?,
                        printed_cost: Some(self.printed().clone()),
                        spell,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// The surge ability's index and the card with its surge cost.
    pub fn surge(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::SurgeAbility { cost, .. } => Some((
                k,
                CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    ..self.clone()
                },
            )),
            _ => None,
        })
    }

    /// The "pay more to cast it as though it had flash" ability's index and the card with its cost plus that more.
    pub fn pay_more_flash(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::PayMoreToCastAsThoughtItHadFlashAbility { cost, extra_costs, .. } => {
                let mut spell = self.spell.clone();
                spell.costs.extend(extra_costs.iter().cloned());
                let extra_mana = if cost.is_empty() { ManaCost::default() } else { ManaCost::parse(cost).ok()? };
                Some((
                    k,
                    CardDef {
                        cost: self.cost.plus(&extra_mana),
                        printed_cost: Some(self.printed().clone()),
                        spell,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// The spectacle ability's index and the card with its spectacle cost.
    pub fn spectacle(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::SpectacleAbility { cost, .. } => Some((
                k,
                CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    ..self.clone()
                },
            )),
            _ => None,
        })
    }

    /// The overload ability's index and the card cast with it: its overload cost, no targets, the "each" effects.
    pub fn overload(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::OverloadAbility { cost, effects, .. } => {
                let mut spell = self.spell.clone();
                spell.effects = effects.clone();
                spell.targets.clear();
                Some((
                    k,
                    CardDef {
                        cost: ManaCost::parse(cost).ok()?,
                        printed_cost: Some(self.printed().clone()),
                        spell,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// The blitz ability's index and the card with its blitz costs.
    pub fn blitz(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::BlitzAbility { mana, cost, .. } => {
                let mut spell = self.spell.clone();
                spell.costs.extend(cost.iter().cloned());
                Some((
                    k,
                    CardDef {
                        cost: ManaCost::parse(mana).ok()?,
                        printed_cost: Some(self.printed().clone()),
                        spell,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// The emerge ability's index, the card with its emerge cost and what it sacrifices.
    pub fn emerge(&self) -> Option<(usize, CardDef, Filter)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::EmergeAbility { cost, filter, .. } => Some((
                k,
                CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    ..self.clone()
                },
                filter.clone().unwrap_or_else(|| Filter(vec![Pred::Type { t: CardType::Creature }])),
            )),
            _ => None,
        })
    }

    /// The offering ability's index, the card with flash, and the filter of permanents it may sacrifice.
    pub fn offering(&self) -> Option<(usize, CardDef, Filter)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::OfferingAbility { filter, .. } => {
                let mut def = self.clone();
                if !def.has(&AbilityDef::FlashAbility) {
                    def.abilities.push(AbilityDef::FlashAbility);
                }
                def.printed_cost = Some(self.printed().clone());
                Some((k, def, filter.clone()))
            }
            _ => None,
        })
    }

    /// The cleave ability's index and the card with its cleave cost and effects.
    pub fn cleave(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::CleaveAbility { cost, effects, targets, .. } => {
                let mut spell = self.spell.clone();
                spell.effects = effects.clone();
                if let Some(targets) = targets {
                    spell.targets = targets.clone();
                }
                Some((
                    k,
                    CardDef {
                        cost: ManaCost::parse(cost).ok()?,
                        printed_cost: Some(self.printed().clone()),
                        spell,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// Bestow: its ability index, and the card as it's cast that way: an Aura spell with enchant creature for its
    /// bestow cost (`BestowAbility.becomeAura`)
    pub fn bestow(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::BestowAbility { cost, costs, .. } => {
                let target: TargetDef =
                    serde_json::from_str(r#"{"class":"TargetPermanent","filter":[{"p":"type","t":"CREATURE"}]}"#)
                        .ok()?;
                let mut spell =
                    SpellDef { effects: vec![EffectDef::AttachEffect], targets: vec![target], ..self.spell.clone() };
                spell.costs.extend(costs.iter().cloned());
                let mut def = CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    spell,
                    ..self.clone()
                };
                def.become_aura();
                Some((k, def))
            }
            _ => None,
        })
    }

    /// Mutate: its ability index, and the card as it's cast that way: for its mutate cost, a creature spell with a
    /// target, a non-Human creature you own (`MutateAbility`)
    pub fn mutate(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::MutateAbility { cost, .. } => {
                let target: TargetDef = serde_json::from_str(
                    r#"{"class":"TargetPermanent","filter":[{"p":"type","t":"CREATURE"},{"p":"owner","who":"you"},
                        {"p":"not","x":{"p":"subtype","s":"Human"}}]}"#,
                )
                .ok()?;
                let def = CardDef {
                    cost: ManaCost::parse(cost).ok()?,
                    printed_cost: Some(self.printed().clone()),
                    spell: SpellDef { targets: vec![target], ..self.spell.clone() },
                    ..self.clone()
                };
                Some((k, def))
            }
            _ => None,
        })
    }

    /// Whether it has mutate (`MutateAbility`)
    pub fn has_mutate(&self) -> bool {
        self.abilities.iter().any(|a| matches!(a, AbilityDef::MutateAbility { .. }))
    }

    /// Bestow's Aura: not a creature, with no creature types, an Aura (`BestowAbility.becomeAura`)
    pub fn become_aura(&mut self) {
        self.types.retain(|t| *t != CardType::Creature);
        self.subtypes.retain(|s| NON_CREATURE_TYPES.contains(&s.as_str()));
        self.all_creature_types = false;
        if !self.subtypes.iter().any(|s| s == "Aura") {
            self.subtypes.push("Aura".into());
        }
    }

    /// Whether it has bestow (`BestowAbility`)
    pub fn has_bestow(&self) -> bool {
        self.abilities.iter().any(|a| matches!(a, AbilityDef::BestowAbility { .. }))
    }

    /// Prototype: its ability index, and the card as it's cast that way (and stays on the battlefield)
    pub fn prototype(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::PrototypeAbility { mana, power, toughness, .. } => {
                let cost = ManaCost::parse(mana).ok()?;
                Some((
                    k,
                    CardDef {
                        colors: cost.colors(),
                        cost,
                        printed_cost: None,
                        power: *power,
                        toughness: *toughness,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    /// Morph or disguise: its ability index, and the face-down spell it's cast as (a 2/2 creature for {3}, its mana
    /// value 0)
    pub fn morph(&self) -> Option<(usize, CardDef)> {
        self.morph_as().map(|(k, def, _)| (k, def))
    }

    /// Morph or disguise: its ability index, the face-down card cast that way and which of the two it is
    pub fn morph_as(&self) -> Option<(usize, CardDef, FaceDown)> {
        let k = self.abilities.iter().position(|a| matches!(a, AbilityDef::MorphAbility { .. }))?;
        let AbilityDef::MorphAbility { disguise, .. } = &self.abilities[k] else { return None };
        let how = if *disguise { FaceDown::Disguise } else { FaceDown::Morph };
        let mut def = self.face_down(how);
        def.cost = ManaCost::parse("{3}").ok()?;
        def.printed_cost = Some(ManaCost::default());
        Some((k, def, how))
    }

    /// This card face down (`BecomesFaceDownCreatureEffect.makeFaceDownObject`): a 2/2 colorless creature with no
    /// name, subtypes or mana cost. It keeps the abilities that work face down (its face-down static, its "turned
    /// face up" triggers), then gets the special actions to turn it face up: its morph or disguise's (with
    /// disguise's ward {2}), then, manifested or cloaked, a creature card's for its mana cost (and cloak's ward)
    pub fn face_down(&self, how: FaceDown) -> CardDef {
        let mut abilities: Vec<AbilityDef> = self.abilities.iter().filter(|a| a.works_face_down()).cloned().collect();
        for a in &self.abilities {
            if let AbilityDef::MorphAbility { costs, megamorph, disguise, .. } = a {
                abilities.push(AbilityDef::TurnFaceUpAbility { costs: costs.clone(), megamorph: *megamorph });
                abilities.extend(face_down_info(*disguise));
            }
        }
        if matches!(how, FaceDown::Manifest | FaceDown::Cloak) && self.is(CardType::Creature) {
            let cost = if self.cost.text.is_empty() { "{0}".to_string() } else { self.cost.text.clone() };
            abilities.push(AbilityDef::TurnFaceUpAbility { costs: vec![CostDef::ManaCost { cost }], megamorph: false });
        }
        if how == FaceDown::Cloak {
            abilities.extend(face_down_info(true));
        }
        CardDef {
            name: String::new(),
            set: self.set.clone(),
            cost: ManaCost::default(),
            types: vec![CardType::Creature],
            subtypes: Vec::new(),
            supertypes: Vec::new(),
            colors: Vec::new(),
            power: 2,
            toughness: 2,
            abilities,
            spell: SpellDef::default(),
            loyalty: None,
            defense: None,
            all_creature_types: false,
            adventure: None,
            back: None,
            transform_back: None,
            omen: false,
            aftermath: false,
            fused: false,
            prepare: None,
            room: Vec::new(),
            printed_cost: None,
            hints: Vec::new(),
            hint_abilities: Vec::new(),
        }
    }

    /// The warp ability's index and the card with its warp cost.
    pub fn warp(&self) -> Option<(usize, CardDef)> {
        self.abilities.iter().enumerate().find_map(|(k, a)| match a {
            AbilityDef::WarpAbility { cost, costs, .. } => {
                let mut spell = self.spell.clone();
                spell.costs.extend(costs.iter().cloned());
                Some((
                    k,
                    CardDef {
                        cost: ManaCost::parse(cost).ok()?,
                        printed_cost: Some(self.printed().clone()),
                        spell,
                        ..self.clone()
                    },
                ))
            }
            _ => None,
        })
    }

    pub fn is_permanent_card(&self) -> bool {
        !self.is(CardType::Instant) && !self.is(CardType::Sorcery)
    }

    /// A fused split card cast with both halves: the card, its spell the halves' as two modes both chosen, the left
    /// then the right (`SpellAbilityType.SPLIT_FUSED`)
    pub fn fused_spell(&self) -> Option<CardDef> {
        if !self.fused || self.room.len() != 2 {
            return None;
        }
        let mut def = self.clone();
        def.room = Vec::new();
        def.fused = false;
        def.abilities = vec![AbilityDef::SpellAbility];
        let halves = |k: usize| ModeDef {
            effects: self.room[k].spell.effects.clone(),
            targets: self.room[k].spell.targets.clone(),
            cost: None,
            paw_print: 0,
        };
        def.spell = SpellDef {
            // (" // " splits it back into the halves' rules for their targets)
            rule: format!("{} // {}", self.room[0].spell.rule, self.room[1].spell.rule),
            modes: vec![halves(0), halves(1)],
            min_modes: 2,
            max_modes: 2,
            ..SpellDef::default()
        };
        Some(def)
    }
}

/// How a permanent came to be face down (`BecomesFaceDownCreatureEffect.FaceDownType`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceDown {
    Morph,
    Disguise,
    Manifest,
    Cloak,
}

impl FaceDown {
    /// The name everyone sees, and its image's (`TokenRepository.XMAGE_IMAGE_NAME_FACE_DOWN_*`)
    pub fn name(self) -> &'static str {
        match self {
            FaceDown::Morph => "Morph",
            FaceDown::Disguise => "Disguise",
            FaceDown::Manifest => "Manifest",
            FaceDown::Cloak => "Cloak",
        }
    }
}

/// The rules a face-down permanent shows for its way to turn face up (`BecomesFaceDownCreatureEffect`'s
/// `InfoEffect`s); disguised or cloaked, the info, then ward {2} and its info
fn face_down_info(disguise: bool) -> Vec<AbilityDef> {
    let info =
        |rule: &str| AbilityDef::SimpleStaticAbility { effects: Vec::new(), graveyard: false, rule: rule.to_string() };
    if !disguise {
        return vec![info("Turn it face up any time for its morph cost.")];
    }
    vec![
        info("Turn it face up any time for its disguise/cloaked cost."),
        AbilityDef::WardAbility {
            effects: vec![EffectDef::CounterUnlessPaysEffect {
                cost: vec![CostDef::ManaCost { cost: "{2}".into() }],
                generic: None,
                exile: false,
                if_they_do: Vec::new(),
            }],
            rule: "ward {2} <i>(Whenever this creature becomes the target of a spell or ability an opponent controls, \
                   counter it unless that player pays {2}.)</i>"
                .into(),
        },
        info(
            "A face-down creature that was cloaked or cast with disguise has ward {2}. <i>(Whenever that creature \
             becomes the target of a spell or ability an opponent controls, counter it unless that player pays \
             {2}.)</i>",
        ),
    ]
}

/// The cards the engine has, by name.
#[derive(Clone, Debug, Default)]
pub struct CardDb {
    cards: HashMap<String, Arc<CardDef>>,
    by_lower: HashMap<String, Arc<CardDef>>,
}

impl Trigger {
    /// Whether this trigger fires while its source sits in `Zone::Command`.
    pub fn works_in_command_zone(&self) -> bool {
        match self {
            Trigger::StepBegins { command: true, .. }
            | Trigger::AttacksWith { command_zone: true, .. }
            | Trigger::AbilityActivated { command: true, .. }
            | Trigger::CommanderPutIntoCommandZone
            | Trigger::CreatureWithP1P1CountersDiesOrCommandZone => true,
            Trigger::StepBeginsZone { zones, .. } => zones.iter().any(|z| z == "COMMAND" || z == "ALL"),
            Trigger::Or { ts } => ts.iter().any(Trigger::works_in_command_zone),
            _ => false,
        }
    }
}

impl CardDb {
    /// Loads every card in a JSON array; a card that doesn't parse is left out and its error returned.
    pub fn load_json(text: &str) -> Result<(CardDb, Vec<String>), String> {
        let values: Vec<serde_json::Value> = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut db = CardDb::default();
        let mut errors = Vec::new();
        for value in values {
            let name = value.get("name").and_then(|n| n.as_str()).unwrap_or("?").to_string();
            match serde_json::from_value::<CardJson>(value).map_err(|e| e.to_string()).and_then(CardDef::from_json) {
                Ok(def) => {
                    let def = Arc::new(def);
                    db.by_lower.insert(def.name.to_ascii_lowercase(), Arc::clone(&def));
                    db.cards.insert(def.name.clone(), def);
                }
                Err(e) => errors.push(format!("{}: {}", name, e)),
            }
        }
        Ok((db, errors))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<CardDef>> {
        self.cards.values()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.cards.keys().map(String::as_str)
    }

    pub fn get(&self, name: &str) -> Option<Arc<CardDef>> {
        if let Some(card) =
            self.cards.get(name).or_else(|| name.split_once(" // ").and_then(|(front, _)| self.cards.get(front)))
        {
            return Some(card.clone());
        }
        // Fallback for accented/diacritic card names imported from Scryfall (e.g. "Nazgûl" -> "Nazgul").
        let folded = fold_ascii_diacritics(name);
        if folded.as_ref() != name {
            if let Some(card) = self
                .cards
                .get(folded.as_ref())
                .or_else(|| folded.split_once(" // ").and_then(|(front, _)| self.cards.get(front)))
            {
                return Some(card.clone());
            }
        }
        // Case-insensitive fallback (e.g. "Celebrate the Mountain-King" -> "Celebrate the Mountain-king").
        let lower = folded.to_ascii_lowercase();
        self.by_lower
            .get(&lower)
            .or_else(|| lower.split_once(" // ").and_then(|(front, _)| self.by_lower.get(front)))
            .cloned()
    }

    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }
}

/// Folds common Latin diacritics and curly punctuation to ASCII for card-name fallback lookup
/// (cards.json stores pure ASCII names such as "Nazgul", "Seance", "Lim-Dul's Vault").
pub fn fold_ascii_diacritics(s: &str) -> std::borrow::Cow<'_, str> {
    if s.is_ascii() {
        return std::borrow::Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => out.push('a'),
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => out.push('A'),
            'æ' => out.push_str("ae"),
            'Æ' => out.push_str("AE"),
            'ç' | 'ć' | 'č' => out.push('c'),
            'Ç' | 'Ć' | 'Č' => out.push('C'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => out.push('e'),
            'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ė' | 'Ę' => out.push('E'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' => out.push('i'),
            'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' => out.push('I'),
            'ñ' | 'ń' => out.push('n'),
            'Ñ' | 'Ń' => out.push('N'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => out.push('o'),
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' => out.push('O'),
            'œ' => out.push_str("oe"),
            'Œ' => out.push_str("OE"),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => out.push('u'),
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' | 'Ů' => out.push('U'),
            'ý' | 'ÿ' => out.push('y'),
            'Ý' | 'Ÿ' => out.push('Y'),
            'ß' => out.push_str("ss"),
            '’' | '‘' | 'ʼ' => out.push('\''),
            '“' | '”' => out.push('"'),
            other => out.push(other),
        }
    }
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mana_costs() {
        let c = ManaCost::parse("{2}{R}{R}").unwrap();
        assert_eq!(c.generic, 2);
        assert_eq!(c.colored[Color::R.index()], 2);
        assert_eq!(c.mana_value(), 4);
        assert_eq!(c.colors(), vec![Color::R]);
        assert!(ManaCost::parse("").unwrap().is_empty());
        let h = ManaCost::parse("{1}{W/U}").unwrap();
        assert_eq!(h.mana_value(), 2);
        assert!(ManaCost::parse("{W/X}").is_err());
        let s = ManaCost::parse("{1}{S}").unwrap();
        assert_eq!((s.generic, s.snow, s.mana_value()), (1, 1, 2));
        assert_eq!(s.snow_as_generic().generic, 2);
    }

    /// every dungeon in dungeons.json loads, with a room trigger per room and each next room in range
    #[test]
    fn dungeons_load() {
        let ds = dungeons();
        let names: Vec<&str> = ds.iter().map(|d| d.def.name.as_str()).collect();
        assert_eq!(names.len(), 3, "{names:?}");
        for d in ds {
            assert_eq!(d.def.abilities.len(), d.rooms.len(), "{}", d.def.name);
            assert!(d.rooms.iter().all(|r| r.next.iter().all(|n| *n < d.rooms.len())), "{}", d.def.name);
        }
        assert!(dungeon("Tomb of Annihilation").is_some());
    }

    #[test]
    fn unknown_classes_leave_a_card_out() {
        let (db, errors) = CardDb::load_json(
            r#"[{"name":"Shock","cost":"{R}","types":["INSTANT"],"spell":{"effects":[{"class":"DamageTargetEffect","amount":2}],"targets":[{"class":"TargetAnyTarget"}]}},
                {"name":"Odd","cost":"{1}","types":["ARTIFACT"],"abilities":[{"class":"SomethingNewAbility"}]}]"#,
        )
        .unwrap();
        assert!(db.get("Shock").is_some());
        assert!(db.get("Odd").is_none());
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn split_and_prepare_names_fall_back_to_front_face() {
        let db = crate::cards();
        let def = db.get("Grave Researcher // Reanimate").expect("front-face fallback should find Grave Researcher");
        assert_eq!(def.name, "Grave Researcher");
    }
}
