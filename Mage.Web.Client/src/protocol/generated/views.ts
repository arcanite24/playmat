/* tslint:disable */
/* eslint-disable */

export interface AbilityPickerView extends Serializable {
    choices?: { [index: string]: string };
    gameView?: GameView;
    message?: string;
}

export interface AccessOverview {
    accounts?: boolean;
    allowlist?: AllowEntry[];
    github?: boolean;
    githubPeople?: number;
    githubProblem?: string;
    githubRepo?: string;
    githubSyncedAt?: number;
    invites?: Invite[];
    mail?: boolean;
    mode?: string;
    notice?: string;
    oidc?: boolean;
    oidcIssuer?: string;
    oidcName?: string;
    oidcOnly?: boolean;
    owner?: string;
    requests?: AccessRequest[];
}

export interface AccessRequest {
    createdAt?: number;
    decidedAt?: number;
    decidedBy?: string;
    email?: string;
    id?: number;
    name?: string;
    note?: string;
    status?: string;
}

export interface AccountDetail {
    account?: AccountRow;
    audit?: AuditEntry[];
    decks?: number;
    feedback?: FeedbackEntry[];
    githubLogin?: string;
    matches?: number;
    matchesQuit?: number;
    oidcName?: string;
    rating?: number;
    reports?: PlayerReport[];
    sessions?: AccountSession[];
    tourneys?: number;
}

export interface AccountEmailStatus {
    email?: string;
    github?: boolean;
    mail?: boolean;
    oidc?: boolean;
    verified?: boolean;
}

export interface AccountRow {
    active?: boolean;
    allowlisted?: boolean;
    career?: boolean;
    email?: string;
    emailVerified?: boolean;
    lastConnection?: number;
    lockedUntil?: number;
    mutedUntil?: number;
    name?: string;
    online?: boolean;
    staffRole?: string;
}

export interface AccountSession {
    connectedAt?: number;
    host?: string;
    lastActivity?: number;
    playing?: string;
    sessionId?: string;
    state?: string;
}

export interface AccountsPage {
    accounts?: AccountRow[];
    offset?: number;
    total?: number;
}

export interface AdaptiveView {
    format?: string;
    games?: number;
    recentGames?: number;
    recentWins?: number;
    sentence?: string;
    skill?: number;
}

export interface Advice extends Serializable {
    hintsLeft?: number;
    kind?: AdviceKind;
    millis?: number;
    reason?: string;
    steps?: AdviceStep[];
    text?: string;
    when?: string;
}

export interface AdviceStep extends Serializable {
    objectId?: string;
    targetIds?: string[];
    text?: string;
}

export interface AllowEntry {
    addedAt?: number;
    addedBy?: string;
    email?: string;
    id?: number;
    name?: string;
    note?: string;
}

export interface Assists {
    assisted?: string;
    career?: boolean;
    hints?: boolean;
    hintsLeft?: number;
    takeBack?: boolean;
    takeBacksLeft?: number;
    why?: string;
}

export interface AuditEntry {
    action?: string;
    actor?: string;
    at?: number;
    detail?: string;
    id?: number;
    reason?: string;
    target?: string;
}

export interface BackupRun {
    at?: number;
    lastOkAt?: number;
    name?: string;
    ok?: boolean;
    problem?: string;
    size?: string;
}

export interface BasicLandSetInfo extends ExpansionSetInfo {
    hasSnowBasics?: boolean;
}

export interface BatchJob {
    created?: number;
    done?: number;
    error?: string;
    finished?: number;
    gameType?: string;
    games?: number;
    id?: string;
    kind?: string;
    maxTurns?: number;
    nameA?: string;
    nameB?: string;
    result?: JobResult;
    seatNames?: string[];
    seed?: number;
    skillA?: number;
    skillB?: number;
    started?: number;
    status?: string;
    user?: string;
}

export interface BatchSeat {
    ai?: string;
    deck?: DeckCardLists;
    name?: string;
    skill?: number;
}

export interface BatchStatus {
    concurrency?: number;
    gamesInFlight?: number;
    gamesPerDay?: number;
    jobs?: BatchJob[];
}

export interface BracketGroupInfo {
    cards?: string[];
    count?: number;
    max?: number;
    name?: string;
}

export interface BracketInfo {
    badCards?: string[];
    groups?: BracketGroupInfo[];
    level?: number;
    name?: string;
    shortName?: string;
    valid?: boolean;
}

export interface BridgeSnapshot {
    bucketLimits?: number[];
    buckets?: number[];
    chars?: number;
    connections?: number;
    heaviest?: CallbackStats[];
    large?: LargeMessage[];
    messages?: number;
    requests?: number;
    startedAt?: number;
    stateChars?: number;
    stateComplete?: number;
    stateFullChars?: number;
    statePatches?: number;
    stateResyncs?: number;
}

export interface CallbackStats {
    chars?: number;
    count?: number;
    maxChars?: number;
    method?: string;
}

export interface CardCriteria {
    black?: boolean;
    blue?: boolean;
    colorMatch?: string;
    colorless?: boolean;
    count?: number;
    doubleFaced?: boolean;
    excludedRarities?: Rarity[];
    format?: string;
    green?: boolean;
    ignoreSetCodes?: string[];
    manaValue?: number;
    manaValueOperator?: string;
    maxCardNumber?: number;
    minCardNumber?: number;
    modalDoubleFaced?: boolean;
    name?: string;
    nameContains?: string;
    nightCard?: boolean;
    notSupertypes?: SuperType[];
    notTypes?: CardType[];
    rarities?: Rarity[];
    red?: boolean;
    rules?: string;
    searchNames?: boolean;
    searchRules?: boolean;
    searchText?: string;
    searchTypes?: boolean;
    setCodes?: string[];
    sortBy?: string;
    start?: number;
    subtypes?: SubType[];
    supertypes?: SuperType[];
    types?: CardType[];
    uniqueNames?: boolean;
    variousArt?: boolean;
    webColors?: string[];
    webExcludedColors?: string[];
    white?: boolean;
}

export interface CardIcon extends Copyable<CardIcon> {
}

export interface CardView extends SimpleCardView {
    ability?: CardView;
    abilityType?: AbilityType;
    alternateName?: string;
    artRect?: ArtRect;
    backFace?: boolean;
    bandedCards?: string[];
    canAttack?: boolean;
    canBlock?: boolean;
    cardIcons?: CardIcon[];
    cardId?: string;
    cardTypes?: CardType[];
    color?: ObjectColor;
    controlledByOwner?: boolean;
    controllerId?: string;
    counters?: CounterView[];
    defense?: string;
    displayFullName?: string;
    displayName?: string;
    extraDeckCard?: boolean;
    faceDown?: boolean;
    flipCard?: boolean;
    frameColor?: ObjectColor;
    frameStyle?: FrameStyle;
    hideInfo?: boolean;
    imageFileName?: string;
    imageNumber?: number;
    inViewerOnly?: boolean;
    isAbility?: boolean;
    isDoubleFacedCard?: boolean;
    isSplitCard?: boolean;
    isToken?: boolean;
    leftSplitCostsStr?: string;
    leftSplitName?: string;
    leftSplitRules?: string[];
    leftSplitTypeLine?: string;
    loyalty?: string;
    mageObjectType?: MageObjectType;
    costChange?: 'reduced' | 'increased' | 'changed';
    manaCostLeftStr?: string[];
    manaCostRightStr?: string[];
    manaValue?: number;
    modifiedManaCostStr?: string[];
    name?: string;
    originalColorIdentity?: string;
    originalIsCopy?: boolean;
    originalPower?: MageInt;
    originalToughness?: MageInt;
    ownerId?: string;
    paid?: boolean;
    pairedCard?: string;
    parentId?: string;
    power?: string;
    rarity?: Rarity;
    rightSplitCostsStr?: string;
    rightSplitName?: string;
    rightSplitRules?: string[];
    rightSplitSpellType?: string;
    rightSplitTypeLine?: string;
    rotate?: boolean;
    rules?: string[];
    secondCardFace?: CardView;
    startingDefense?: string;
    startingLoyalty?: string;
    subTypes?: SubType[];
    superTypes?: SuperType[];
    targets?: string[];
    toughness?: string;
    transformable?: boolean;
    transformed?: boolean;
    zone?: Zone;
}

export interface CareerAchievement {
    achieved?: boolean;
    at?: number;
    coins?: number;
    cosmetic?: CareerCosmetic;
    family?: string;
    holders?: number;
    id?: string;
    name?: string;
    points?: number;
    pointsTotal?: number;
    progress?: number;
    scope?: string;
    secret?: boolean;
    target?: number;
    text?: string;
    tier?: number;
    tiers?: CareerAchievementTier[];
    tokens?: number;
    xp?: number;
}

export interface CareerAchievementTier {
    at?: number;
    coins?: number;
    cosmetic?: CareerCosmetic;
    holders?: number;
    points?: number;
    target?: number;
    text?: string;
    tokens?: number;
    xp?: number;
}

export interface CareerAdminView {
    cappedPairs?: { [index: string]: number };
    coins?: number;
    collection?: boolean;
    games?: PaidGame[];
    level?: number;
    xp?: number;
}

export interface CareerArchenemyEncounter {
    archenemyLife?: number;
    beaten?: boolean;
    challengerLife?: number;
    commander?: boolean;
    cover?: CareerCover;
    id?: string;
    mode?: string;
    name?: string;
    opponents?: string[];
    text?: string;
}

export interface CareerArchenemyState {
    encounters?: CareerArchenemyEncounter[];
    schemes?: CareerScheme[];
}

export interface CareerAscension {
    level?: number;
    text?: string;
    title?: string;
}

export interface CareerBonus {
    coins?: number;
    text?: string;
    tokens?: number;
    xp?: number;
}

export interface CareerCabinet {
    body?: string;
    trim?: string;
}

export interface CareerCampaign {
    bosses?: number;
    chapters?: CareerChapter[];
    colors?: string;
    deckType?: string;
    done?: number;
    format?: string;
    gameType?: string;
    id?: string;
    missing?: string[];
    name?: string;
    open?: boolean;
    order?: number;
    prologue?: string;
    requires?: string[];
    school?: boolean;
    summary?: string;
    text?: string;
    total?: number;
}

export interface CareerCard {
    cardNumber?: string;
    convertedTo?: string;
    count?: number;
    name?: string;
    rarity?: string;
    setCode?: string;
}

export interface CardStyleLayers {
    bg?: boolean;
    fg?: boolean;
    foilMask?: boolean;
    frame?: boolean;
    fx?: boolean;
    mg?: boolean;
    popoutBleed?: number;
    vfx?: boolean;
}

export interface CareerCatalogItem {
    accent?: string;
    card?: string;
    color?: string;
    dark?: string;
    dye?: string;
    es?: string;
    finish?: string;
    frameVariant?: string;
    free?: boolean;
    id?: string;
    kind?: string;
    ladder?: string;
    layers?: CardStyleLayers;
    light?: string;
    mastery?: string;
    name?: string;
    path?: string;
    price?: number;
    rank?: number;
    rarity?: string;
    ring?: string;
    series?: string;
    set?: string;
    shades?: string[];
    sources?: CareerCosmeticSource[];
    stickers?: CareerSticker[];
    style?: string;
    treatment?: string;
}

export interface CareerChallenge {
    attempts?: number;
    bestLife?: number;
    bestTurns?: number;
    board?: CareerChallengeEntry[];
    boardMode?: string;
    cover?: CareerCover;
    format?: string;
    id?: string;
    name?: string;
    opponentName?: string;
    planeChase?: boolean;
    rule?: string;
    skill?: number;
    text?: string;
    twists?: CareerTwists;
    week?: string;
    won?: boolean;
}

export interface CareerChallengeEntry {
    attempts?: number;
    life?: number;
    rank?: number;
    turns?: number;
    user?: string;
    won?: boolean;
    you?: boolean;
}

export interface CareerChapter {
    color?: string;
    deckName?: string;
    done?: boolean;
    id?: string;
    name?: string;
    nodes?: CareerNode[];
    text?: string;
    unlockSet?: string;
}

export interface CareerCosmetic {
    id?: string;
    kind?: string;
}

export interface CareerCosmeticSource {
    at?: number;
    kind?: string;
    ref?: string;
}

export interface CareerCover {
    cardNumber?: string;
    name?: string;
    setCode?: string;
}

export interface CareerDaily {
    day?: string;
    firstPersonGamePaid?: boolean;
    firstPersonGameXp?: number;
    firstWinPaid?: boolean;
    firstWinXp?: number;
    games?: number;
    nextWin?: number;
    winCoins?: number[];
    wins?: number;
}

export interface CareerDailyPuzzle {
    attempts?: number;
    date?: string;
    puzzle?: CareerPuzzle;
    seconds?: number;
    solved?: boolean;
    solvers?: number;
    tries?: number;
}

export interface CareerGameResult {
    achievements?: CareerAchievement[];
    assisted?: string;
    bonuses?: CareerBonus[];
    career?: boolean;
    coins?: number;
    gameKey?: string;
    ghostOwner?: string;
    kind?: string;
    levelAfter?: number;
    levelBefore?: number;
    levelRewards?: CareerLevelReward[];
    masteries?: CareerMasteryRank[];
    mode?: CareerModeResult;
    moments?: CareerMoment[];
    note?: string;
    opened?: string[];
    opponent?: string;
    opponentAvatar?: string;
    opponentColors?: string;
    opponentCover?: CareerCover;
    opponentKind?: string;
    opponentTitle?: string;
    packs?: number;
    petBond?: CareerPetBondResult;
    quests?: CareerQuestProgress[];
    ranked?: LadderResult;
    renownAfter?: number;
    renownBefore?: number;
    tokens?: number;
    weekly?: CareerWeekly;
    won?: boolean;
    xp?: number;
    xpBefore?: number;
    xpForNext?: number;
    xpIntoLevel?: number;
}

export interface CareerGauntletState {
    ascension?: CareerAscension[];
    ascensionOpen?: number;
    bestWins?: number;
    entryCoins?: number;
    maxWins?: number;
    modes?: CareerRunChoice[];
    recent?: CareerRun[];
    relics?: CareerRelic[];
    rewards?: CareerRunReward[];
    run?: CareerRun;
    variants?: CareerRunChoice[];
}

export interface CareerHall {
    achievements?: CareerAchievement[];
    players?: number;
    points?: number;
    rank?: number;
    rankNames?: string[];
    rankPoints?: number[];
    recent?: CareerAchievement[];
}

export interface CareerHorde {
    attempts?: number;
    beaten?: boolean;
    bestLife?: number;
    bestTurns?: number;
    cover?: CareerCover;
    deckSize?: number;
    difficulty?: string;
    flip?: number;
    id?: string;
    life?: number;
    name?: string;
    rampEvery?: number;
    survive?: number;
    text?: string;
}

export interface CareerLesson {
    cards?: string[];
    text?: string;
    title?: string;
}

export interface CareerLevelReward {
    coins?: number;
    cosmetic?: CareerCosmetic;
    level?: number;
    packs?: number;
    tokens?: number;
    wildcard?: string;
}

export interface CareerLevelTrack {
    level?: number;
    rewards?: CareerLevelReward[];
    unlocks?: CareerCosmetic[];
    xp?: number;
    xpForNext?: number;
    xpIntoLevel?: number;
}

export interface CareerLimitedCoach {
    pairs?: PairAdvice[];
}

export interface CareerLimitedRun {
    added?: CareerPoolCard[];
    deck?: DeckCardInfo[];
    id?: string;
    kind?: string;
    losses?: number;
    maxGames?: number;
    maxLosses?: number;
    maxWins?: number;
    nextReward?: number;
    pack?: CareerPoolCard[];
    phase?: string;
    pick?: number;
    picks?: PickRecord[];
    pool?: CareerPoolCard[];
    round?: number;
    setCode?: string;
    setName?: string;
    shape?: string;
    signals?: ColorSignal[];
    state?: string;
    wins?: number;
}

export interface CareerLimitedState {
    draftEntry?: number;
    draftRewards?: number[];
    recent?: CareerLimitedRun[];
    run?: CareerLimitedRun;
    sealedEntry?: number;
    sealedRewards?: number[];
    shapes?: LimitedShape[];
}

export interface CareerLines {
    bigPlay?: string;
    intro?: string;
    lose?: string;
    lowLife?: string;
    nemesis?: string;
    win?: string;
}

export interface CareerLiveQuest {
    before?: number;
    now?: number;
    target?: number;
    text?: string;
}

export interface CareerMachine {
    archived?: boolean;
    blurb?: string;
    blurbEs?: string;
    cabinet?: CareerCabinet;
    es?: string;
    id?: string;
    kind?: string;
    name?: string;
    reward?: CareerCosmetic;
    sets?: CareerMachineSet[];
    title?: CareerCosmetic;
    wave?: number;
}

export interface CareerMachineItem {
    accent?: string;
    card?: string;
    color?: string;
    dark?: string;
    dye?: string;
    es?: string;
    fgPrompt?: string;
    finish?: string;
    foilPrompt?: string;
    frameVariant?: string;
    id?: string;
    kind?: string;
    layers?: CardStyleLayers;
    light?: string;
    name?: string;
    rarity?: string;
    ring?: string;
    shades?: string[];
    style?: string;
    subject?: string;
    treatment?: string;
}

export interface CareerMachineSet {
    capsule?: string;
    es?: string;
    id?: string;
    items?: CareerMachineItem[];
    name?: string;
    reward?: CareerCosmetic;
    style?: string;
}

export interface CareerMachines {
    bundles?: number[];
    coins?: number;
    machines?: CareerMachine[];
    owned?: string[];
    styles?: { [index: string]: string };
    tokenPrice?: number;
    tokens?: number;
}

export interface CareerMastery {
    games?: number;
    kind?: string;
    maxRank?: number;
    nextAt?: number;
    rank?: number;
    track?: string;
}

export interface CareerMasteryRank {
    coins?: number;
    cosmetic?: CareerCosmetic;
    rank?: number;
    track?: string;
    xp?: number;
}

export interface CareerMatch {
    opponentId?: string;
    tableId?: string;
    warm?: CareerCover[];
}

export interface CareerMinedPuzzle {
    attempts?: number;
    created?: number;
    depth?: number;
    id?: string;
    name?: string;
    source?: string;
    stars?: number;
    text?: string;
}

export interface CareerModeResult {
    coins?: number;
    cosmetics?: CareerCosmetic[];
    kind?: string;
    lines?: string[];
    ref?: string;
    stars?: number;
    title?: string;
    trial?: boolean;
    unlockedSet?: string;
    xp?: number;
}

export interface CareerMoment {
    id?: string;
    text?: string;
    turn?: number;
    value?: number;
}

export interface CareerNode {
    after?: string;
    before?: string;
    boss?: boolean;
    choice?: string;
    cover?: CareerCover;
    deckName?: string;
    gameType?: string;
    hint?: string;
    id?: string;
    lesson?: CareerLesson;
    name?: string;
    objective?: string;
    opponentName?: string;
    options?: CareerOption[];
    others?: CareerSeat[];
    requires?: string[];
    reward?: CareerReward;
    sideboard?: string;
    skill?: number;
    state?: string;
    text?: string;
    tips?: CareerTip[];
    twists?: CareerTwists;
    type?: string;
    winsNeeded?: number;
}

export interface CareerOffer {
    draftPick?: number;
    event?: string;
    kind?: string;
    node?: string;
    options?: CareerOfferOption[];
    pick?: number;
    round?: number;
    text?: string;
    title?: string;
}

export interface CareerOfferOption {
    cards?: CareerRunCard[];
    color?: string;
    id?: string;
    kind?: string;
    name?: string;
    price?: number;
    text?: string;
}

export interface CareerOpponent {
    aiType?: string;
    bounty?: number;
    colors?: string;
    cover?: CareerCover;
    format?: string;
    id?: string;
    lines?: CareerLines;
    lists?: number;
    name?: string;
    nemesis?: boolean;
    pips?: number;
    pod?: boolean;
    podNames?: string[];
    raid?: boolean;
    rivalBefore?: string;
    rivalChapter?: number;
    style?: string[];
    tagline?: string;
    tier?: number;
    tierName?: string;
    twists?: CareerTwists;
    unlocked?: boolean;
    winCoins?: number;
    wins?: number;
}

export interface CareerOption {
    id?: string;
    reward?: CareerReward;
    text?: string;
}

export interface CareerPackResult {
    cards?: CareerCard[];
    profile?: CareerProfile;
    setCode?: string;
}

export interface CareerPayout {
    at?: number;
    coins?: number;
    matchKey?: string;
    note?: string;
    opponent?: string;
    won?: boolean;
    xp?: number;
}

export interface CareerPetBondResult {
    nextTierXp?: number;
    petId?: string;
    tier?: number;
    tieredUp?: boolean;
    unlockedTitle?: string;
    xp?: number;
    xpGained?: number;
}

export interface CareerPetProgress {
    games?: number;
    id?: string;
    nextTierXp?: number;
    style?: string;
    tier?: number;
    unlockedStyles?: string[];
    wins?: number;
    xp?: number;
}

export interface CareerPoolCard {
    cardNumber?: string;
    colors?: string;
    creature?: boolean;
    land?: boolean;
    manaValue?: number;
    name?: string;
    rarity?: string;
    rating?: number;
    removal?: boolean;
    setCode?: string;
}

export interface CareerPreconResult {
    deck?: CareerSavedDeck;
    free?: boolean;
    profile?: CareerProfile;
    starterId?: string;
}

export interface CareerProfile {
    capsuleTokens?: number;
    cards?: number;
    coins?: number;
    collection?: boolean;
    countAiGames?: boolean;
    created?: number;
    level?: number;
    losses?: number;
    packTokens?: number;
    renown?: number;
    showProgress?: boolean;
    starter?: string;
    wildcards?: Wildcards;
    wins?: number;
    xp?: number;
}

export interface CareerPublicProfile {
    achievements?: number;
    achievementsTotal?: number;
    games?: number;
    level?: number;
    levelSize?: number;
    levelXp?: number;
    points?: number;
    rank?: string;
    recent?: PaidGame[];
    wins?: number;
    xp?: number;
}

export interface CareerPull {
    card?: string;
    item?: string;
    kind?: string;
    machineDone?: boolean;
    machineRewards?: CareerCosmetic[];
    name?: string;
    set?: string;
    setDone?: boolean;
    setReward?: CareerCosmetic;
}

export interface CareerPullResult {
    left?: number;
    machine?: string;
    pulls?: CareerPull[];
    tokens?: number;
}

export interface CareerPuzzle {
    attempts?: number;
    hint?: string;
    id?: string;
    name?: string;
    number?: number;
    objective?: string;
    open?: boolean;
    opponent?: CareerPuzzleSide;
    protect?: string;
    series?: string;
    solved?: boolean;
    stars?: number;
    text?: string;
    you?: CareerPuzzleSide;
}

export interface CareerPuzzleSide extends Serializable {
    battlefield?: string[];
    graveyard?: string[];
    hand?: string[];
    library?: string[];
    life?: number;
}

export interface CareerQuest {
    coins?: number;
    counts?: string;
    id?: string;
    progress?: number;
    slot?: number;
    target?: number;
    text?: string;
    weekly?: boolean;
    xp?: number;
}

export interface CareerQuestProgress {
    after?: number;
    before?: number;
    coins?: number;
    completed?: boolean;
    id?: string;
    target?: number;
    text?: string;
    xp?: number;
}

export interface CareerQuests {
    canReroll?: boolean;
    quests?: CareerQuest[];
    today?: string;
}

export interface CareerRank {
    badge?: string;
    tier?: number;
    tierName?: string;
}

export interface CareerRelic {
    id?: string;
    name?: string;
    opponent?: CareerTwists;
    run?: string;
    text?: string;
    you?: CareerTwists;
}

export interface CareerReward {
    coins?: number;
    cosmetics?: CareerCosmetic[];
    deckCards?: boolean;
    packs?: number;
    unlockSet?: string;
    wildcard?: string;
    xp?: number;
}

export interface CareerRun {
    ascension?: number;
    ascensionTitle?: string;
    at?: string;
    bosses?: CareerRunBoss[];
    choices?: string[];
    colors?: string;
    commander?: CareerRunCard;
    deck?: CareerRunCard[];
    deckSize?: number;
    ended?: number;
    id?: string;
    losses?: number;
    map?: CareerRunNode[][];
    maxWins?: number;
    mode?: string;
    next?: CareerRunBoss;
    offer?: CareerOffer;
    planeChase?: boolean;
    relics?: CareerRelic[];
    runCoins?: number;
    seed?: string;
    started?: number;
    state?: string;
    variant?: string;
    wins?: number;
    woundLife?: number;
    wounds?: number;
}

export interface CareerRunBoss {
    beaten?: boolean;
    cover?: CareerCover;
    name?: string;
    number?: number;
    secondName?: string;
    skill?: number;
    skirmish?: boolean;
    twists?: CareerTwists;
    type?: string;
}

export interface CareerRunCard {
    amount?: number;
    cardNumber?: string;
    name?: string;
    setCode?: string;
}

export interface CareerRunChoice {
    id?: string;
    name?: string;
    text?: string;
}

export interface CareerRunNode {
    id?: string;
    links?: string[];
    opponent?: CareerRunBoss;
    row?: number;
    state?: string;
    type?: string;
}

export interface CareerRunReward {
    coins?: number;
    packs?: number;
    wildcard?: string;
    wins?: number;
}

export interface CareerSavedDeck {
    active?: boolean;
    deck?: DeckCardLists;
    format?: string;
    id?: string;
    missing?: string[];
    name?: string;
    source?: string;
    updated?: number;
}

export interface CareerScheme {
    id?: string;
    name?: string;
    text?: string;
}

export interface CareerSeat {
    cover?: CareerCover;
    name?: string;
    skill?: number;
}

export interface CareerSetProgress {
    name?: string;
    owned?: number;
    setCode?: string;
    total?: number;
}

export interface CareerShopSet {
    category?: string;
    cover?: CareerCover;
    locked?: boolean;
    name?: string;
    price?: number;
    releaseDate?: string;
    setCode?: string;
    unlockedBy?: string;
}

export interface CareerStarter {
    cards?: number;
    colors?: string;
    cover?: CareerCover;
    format?: string;
    id?: string;
    name?: string;
    track?: string;
}

export interface CareerState {
    adaptive?: AdaptiveView;
    commanderPreconGift?: boolean;
    enabled?: boolean;
    ownedPrecons?: string[];
    profile?: CareerProfile;
    questPref?: string;
    rank?: CareerRank;
    recent?: CareerPayout[];
}

export interface CareerSticker {
    es?: string;
    id?: string;
    phrase?: string;
}

export interface CareerSwarmRedeemResult {
    account?: string;
    capsuleTokensAwarded?: number;
    creditRemaining?: number;
    creditSpent?: number;
    tokens?: number;
}

export interface CareerThgPair {
    beaten?: boolean;
    commander?: boolean;
    cover?: CareerCover;
    enemies?: string[];
    id?: string;
    name?: string;
    teamLife?: number;
    text?: string;
}

export interface CareerThgPartner {
    archetype?: string;
    commander?: boolean;
    cover?: CareerCover;
    id?: string;
    name?: string;
    text?: string;
}

export interface CareerThgState {
    pairs?: CareerThgPair[];
    partners?: CareerThgPartner[];
}

export interface CareerTip {
    on?: string;
    text?: string;
    title?: string;
}

export interface CareerTwists extends Serializable {
    emblem?: string;
    extraCards?: number;
    lifeBonus?: number;
    permanents?: string[];
    startingLife?: number;
    timed?: TimedTwist[];
}

export interface CareerWeekly {
    goals?: number[];
    nextGoal?: number;
    week?: string;
    wins?: number;
}

export interface ChatMessage extends Serializable {
    color?: MessageColor;
    message?: string;
    messageType?: MessageType;
    soundToPlay?: SoundToPlay;
    time?: DateAsNumber;
    turnInfo?: string;
    username?: string;
}

export interface Choice extends Serializable, Copyable<Choice> {
}

export interface ChoiceImpl extends Choice {
    choice?: string;
    choiceKey?: string;
    choices?: string[];
    chosenNormal?: boolean;
    chosenSpecial?: boolean;
    hintData?: { [index: string]: string[] };
    hintType?: ChoiceHintType;
    keyChoices?: { [index: string]: string };
    manaColorChoice?: boolean;
    message?: string;
    required?: boolean;
    searchEnabled?: boolean;
    searchText?: string;
    sortData?: { [index: string]: number };
    specialCanBeEmpty?: boolean;
    specialEnabled?: boolean;
    specialHint?: string;
    specialText?: string;
    subMessage?: string;
}

export interface ClientError {
    appVersion?: string;
    context?: string;
    message?: string;
    path?: string;
    source?: string;
    stack?: string;
    userAgent?: string;
}

export interface ClientErrorGroup {
    appVersion?: string;
    context?: string;
    count?: number;
    fingerprint?: string;
    firstSeen?: number;
    id?: number;
    lastSeen?: number;
    lastUser?: string;
    message?: string;
    path?: string;
    regressed?: boolean;
    resolved?: boolean;
    resolvedAt?: number;
    resolvedBy?: string;
    source?: string;
    stack?: string;
    userAgent?: string;
}

export interface ColorSignal {
    color?: string;
    strength?: number;
}

export interface CombatGroupView extends Serializable {
    attackers?: { [index: string]: CardView };
    blockers?: { [index: string]: CardView };
    defenderId?: string;
    defenderName?: string;
    isBlocked?: boolean;
}

export interface CommandObjectView extends SelectableObjectView {
}

export interface CommanderView extends CardView, CommandObjectView, Serializable {
}

export interface Comparable<T> {
}

export interface ContentPackView {
    author?: string;
    campaigns?: number;
    challenges?: number;
    decks?: number;
    id?: string;
    loaded?: boolean;
    name?: string;
    opponents?: number;
    problems?: string[];
    puzzles?: number;
    version?: string;
}

export interface Copyable<T> {
}

export interface CounterView extends Serializable {
    count?: number;
    name?: string;
}

export interface DeckCardInfo extends Serializable, Copyable<DeckCardInfo> {
    amount?: number;
    cardName?: string;
    cardNumber?: string;
    setCode?: string;
}

export interface DeckCardLayout extends Copyable<DeckCardLayout> {
    cards?: DeckCardInfo[][][];
    settings?: string;
}

export interface DeckCardLists extends Serializable, Copyable<DeckCardLists> {
    author?: string;
    cardLayout?: DeckCardLayout;
    cards?: DeckCardInfo[];
    name?: string;
    sideboard?: DeckCardInfo[];
    sideboardLayout?: DeckCardLayout;
}

export interface DeckPutResult {
    stored?: boolean;
    updatedAt?: number;
}

export interface DeckSourceStatus {
    site?: string;
    status?: string;
}

export interface DeckSyncEntry {
    data?: string;
    deleted?: boolean;
    id?: string;
    name?: string;
    updatedAt?: number;
}

export interface DeckValidationResult {
    commanderBrackets?: BracketInfo[];
    deckType?: string;
    edhPowerCards?: string[];
    edhPowerDetails?: string[];
    edhPowerLevel?: number;
    errors?: ErrorInfo[];
    name?: string;
    partlyValid?: boolean;
    shortName?: string;
    valid?: boolean;
}

export interface DeckView extends Serializable {
    cards?: { [index: string]: SimpleCardView };
    name?: string;
    sideboard?: { [index: string]: SimpleCardView };
}

export interface DirectoryPage {
    enabled?: boolean;
    offset?: number;
    pageSize?: number;
    players?: DirectoryPlayer[];
    total?: number;
}

export interface DirectoryPlayer {
    level?: number;
    name?: string;
    online?: boolean;
    status?: string;
}

export interface Disk {
    free?: number;
    problem?: string;
    total?: number;
}

export interface DraftClientMessage extends Serializable {
    draftPickView?: DraftPickView;
    draftView?: DraftView;
}

export interface DraftPickSuggest extends Serializable {
    cardId?: string;
    info?: string;
    rank?: number;
    source?: string;
}

export interface DraftPickView extends Serializable {
    booster?: { [index: string]: SimpleCardView };
    pickSuggests?: DraftPickSuggest[];
    picking?: boolean;
    picks?: { [index: string]: SimpleCardView };
    timeout?: number;
}

export interface DraftView extends Serializable {
    boosterNum?: number;
    cardNum?: number;
    isCube?: boolean;
    players?: string[];
    setCodes?: string[];
    setNames?: string[];
}

export interface DungeonView extends CommandObjectView, Serializable {
    expansionSetCode?: string;
    id?: string;
    imageFileName?: string;
    imageNumber?: number;
    name?: string;
    playableStats?: PlayableObjectStats;
    rules?: string[];
}

export interface EmblemView extends CommandObjectView, Serializable {
    cardNumber?: string;
    expansionSetCode?: string;
    id?: string;
    imageFileName?: string;
    imageNumber?: number;
    name?: string;
    playableStats?: PlayableObjectStats;
    rules?: string[];
    usesVariousArt?: boolean;
}

export interface ErrorInfo {
    cardName?: string;
    group?: string;
    message?: string;
    type?: string;
}

export interface ExpansionSetInfo {
    blockName?: string;
    hasBasicLands?: boolean;
    hasBoosters?: boolean;
    name?: string;
    releaseDate?: number;
    setCode?: string;
    type?: string;
}

export interface FeedbackEntry {
    context?: string;
    createdAt?: number;
    handledAt?: number;
    handledBy?: string;
    id?: number;
    message?: string;
    note?: string;
    status?: string;
    title?: string;
    type?: string;
    userName?: string;
}

export interface GameClientMessage extends Serializable {
    cardsView1?: { [index: string]: CardView };
    cardsView2?: { [index: string]: CardView };
    choice?: Choice;
    flag?: boolean;
    gameView?: GameView;
    max?: number;
    message?: string;
    messages?: MultiAmountMessage[];
    min?: number;
    options?: { [index: string]: Serializable };
    targets?: string[];
}

export interface GameEndView extends Serializable {
    additionalInfo?: string;
    clientPlayer?: PlayerView;
    endTime?: DateAsNumber;
    gameInfo?: string;
    loses?: number;
    matchInfo?: string;
    matchView?: MatchView;
    opponentDecks?: { [index: string]: string };
    players?: PlayerView[];
    startTime?: DateAsNumber;
    wins?: number;
    winsNeeded?: number;
    won?: boolean;
}

export interface GameEventView extends Serializable {
    amount?: number;
    combat?: boolean;
    counter?: string;
    fromZone?: string;
    kind?: GameEventKind;
    playerId?: string;
    seq?: number;
    sourceId?: string;
    sourceName?: string;
    targetId?: string;
    targetName?: string;
    toZone?: string;
}

export interface GameRecord {
    first?: string;
    lifeA?: number;
    lifeB?: number;
    lifeBySeat?: number[];
    mined?: number;
    n?: number;
    replayId?: string;
    seed?: number;
    turns?: number;
    winner?: string;
}

export interface GameTypeView extends Serializable {
    maxPlayers?: number;
    minPlayers?: number;
    name?: string;
    numTeams?: number;
    playersPerTeam?: number;
    useAttackOption?: boolean;
    useRange?: boolean;
}

export interface GameView extends Serializable {
    activePlayerId?: string;
    activePlayerName?: string;
    attackOption?: MultiplayerAttackOption;
    bufferTime?: number;
    canPlayObjects?: PlayableObjectsList;
    combat?: CombatGroupView[];
    companion?: RevealedView[];
    daytime?: boolean;
    events?: GameEventView[];
    exiles?: { [index: string]: CardView }[];
    gameCycle?: number;
    lookedAt?: LookedAtView[];
    myHand?: { [index: string]: CardView };
    myHelperEmblems?: { [index: string]: CardView };
    myPlayerId?: string;
    opponentHands?: { [index: string]: { [index: string]: SimpleCardView } };
    phase?: TurnPhase;
    players?: PlayerView[];
    priorityPlayerName?: string;
    priorityTime?: number;
    rangeOfInfluence?: RangeOfInfluence;
    revealed?: RevealedView[];
    rollbackTurnsAllowed?: boolean;
    special?: boolean;
    stack?: { [index: string]: CardView };
    step?: PhaseStep;
    totalEffectsCount?: number;
    totalErrorsCount?: number;
    turn?: number;
    watchedHands?: { [index: string]: { [index: string]: SimpleCardView } };
}

export interface GhostDeck {
    code?: string;
    created?: number;
    name?: string;
    played?: number;
    won?: number;
}

export interface GhostOpponent {
    code?: string;
    deck?: DeckCardLists;
    name?: string;
    owner?: string;
    played?: number;
    won?: number;
}

export interface GithubSignInResult {
    nameProblem?: string;
    rememberToken?: string;
    resume?: string;
    suggestedName?: string;
    userName?: string;
}

export interface HomeActivity {
    days?: number[];
    games?: HomeGame[];
    streak?: number;
}

export interface HomeGame {
    at?: number;
    career?: boolean;
    opponent?: string;
    won?: boolean;
}

export interface ImportedDeck {
    author?: string;
    commanders?: DeckCardInfo[];
    companion?: DeckCardInfo[];
    cover?: DeckCardInfo;
    description?: string;
    format?: string;
    main?: DeckCardInfo[];
    maybeboardCount?: number;
    name?: string;
    remoteId?: string;
    remoteUpdatedAt?: number;
    side?: DeckCardInfo[];
    site?: string;
    url?: string;
}

export interface InboxNote {
    created?: number;
    id?: number;
    kind?: string;
    ref?: string;
    seen?: boolean;
    text?: string;
}

export interface Invite {
    code?: string;
    createdAt?: number;
    createdBy?: string;
    expiresAt?: number;
    maxUses?: number;
    note?: string;
    revoked?: boolean;
    usedBy?: string;
    uses?: number;
}

export interface InviteCheck {
    expiresAt?: number;
    reason?: string;
    valid?: boolean;
}

export interface JobResult {
    aFirst?: number;
    aFirstWins?: number;
    closest?: GameRecord[];
    draws?: number;
    errors?: number;
    games?: GameRecord[];
    mined?: number;
    turns?: number;
    winsA?: number;
    winsB?: number;
    winsBySeat?: number[];
}

export interface JobSpec {
    aiA?: string;
    aiB?: string;
    deckA?: DeckCardLists;
    deckB?: DeckCardLists;
    deckType?: string;
    extraSeats?: BatchSeat[];
    gameType?: string;
    games?: number;
    keepReplays?: number;
    maxTurns?: number;
    minePuzzles?: boolean;
    nameA?: string;
    nameB?: string;
    seed?: number;
    skillA?: number;
    skillB?: number;
}

export interface LadderArchetypeStat {
    archetype?: string;
    drew?: number;
    lost?: number;
    won?: number;
}

export interface LadderContract {
    claimed?: boolean;
    coins?: number;
    done?: boolean;
    id?: string;
    progress?: number;
    target?: number;
    tokens?: number;
    xp?: number;
}

export interface LadderDeckCard {
    amount?: number;
    name?: string;
}

export interface LadderDeckStat {
    deck?: string;
    drew?: number;
    lost?: number;
    won?: number;
}

export interface LadderFieldEntry {
    archetype?: string;
    decks?: number;
    lost?: number;
    sampleDecks?: string[];
    won?: number;
}

export interface LadderGame {
    botArchetype?: string;
    deck?: string;
    delta?: number;
    ended?: number;
    gameScore?: string;
    ghostOwner?: string;
    id?: string;
    inspectable?: boolean;
    opponent?: LadderOpponent;
    opponentKind?: string;
    podOpponents?: LadderOpponent[];
    started?: number;
    status?: string;
    stepAfter?: number;
    stepBefore?: number;
    turns?: number;
}

export interface LadderMatch {
    gameId?: string;
    ghostOwner?: string;
    opponent?: LadderOpponent;
    opponentKind?: string;
    podOpponents?: LadderOpponent[];
    tableId?: string;
    warm?: CareerCover[];
}

export interface LadderMatchFound {
    format?: string;
    gameId?: string;
    ghostOwner?: string;
    opponent?: LadderOpponent;
    opponentKind?: string;
    podOpponents?: LadderOpponent[];
    queue?: string;
    tableId?: string;
    warm?: CareerCover[];
}

export interface LadderMythicRow {
    archetype?: string;
    bot?: boolean;
    colors?: string;
    deckName?: string;
    games?: number;
    name?: string;
    rank?: number;
    rating?: number;
    you?: boolean;
}

export interface LadderOpponent {
    archetype?: string;
    avatar?: string;
    botId?: string;
    colors?: string;
    deckHidden?: boolean;
    deckName?: string;
    frame?: string;
    ghostOwner?: string;
    keyCards?: string[];
    name?: string;
    opponentKind?: string;
    playmat?: string;
    search?: string;
    sleeve?: string;
    tagline?: string;
    tier?: string;
    title?: string;
    vsLost?: number;
    vsWon?: number;
}

export interface LadderOpponentDeck {
    archetype?: string;
    botId?: string;
    colors?: string;
    deckName?: string;
    gameId?: string;
    ghostOwner?: string;
    main?: LadderDeckCard[];
    opponentKind?: string;
    opponentName?: string;
    podDecks?: LadderOpponentDeck[];
    sideboard?: LadderDeckCard[];
    tagline?: string;
}

export interface LadderPastSeason {
    coins?: number;
    endLabel?: string;
    mythicWildcards?: number;
    packs?: number;
    peakLabel?: string;
    peakRank?: string;
    peakStep?: number;
    placedLabel?: string;
    season?: number;
    seasonName?: string;
    tokens?: number;
}

export interface LadderPlayOptions {
    fastPacing?: boolean;
    pod?: boolean;
    preferHumans?: boolean;
}

export interface LadderPrefs {
    fastPacing?: boolean;
    preferHumans?: boolean;
    shareRankedGhosts?: boolean;
}

export interface LadderQueueJoinResult {
    format?: string;
    match?: LadderMatch;
    queue?: string;
    queued?: boolean;
    waitSecs?: number;
}

export interface LadderQueueStatus {
    elapsedSecs?: number;
    format?: string;
    queue?: string;
    state?: string;
    waitSecs?: number;
}

export interface LadderResult {
    bonus?: boolean;
    coins?: number;
    contractsCompleted?: string[];
    cosmetics?: CareerCosmetic[];
    delta?: number;
    format?: string;
    ghostOwner?: string;
    labelAfter?: string;
    labelBefore?: string;
    mythicRating?: number;
    opponent?: LadderOpponent;
    opponentKind?: string;
    packs?: number;
    placement?: number;
    podOpponents?: LadderOpponent[];
    queue?: string;
    reached?: string[];
    status?: string;
    stepAfter?: number;
    stepBefore?: number;
    streak?: number;
    tableId?: string;
    tokens?: number;
    wildcards?: { [index: string]: number };
}

export interface LadderSeasonEndPreview {
    coins?: number;
    mythicWildcards?: number;
    packs?: number;
    tokens?: number;
}

export interface LadderState {
    archetypeStats?: LadderArchetypeStat[];
    contracts?: LadderContract[];
    deckStats?: LadderDeckStat[];
    drew?: number;
    fieldMeta?: LadderFieldEntry[];
    floorLabel?: string;
    format?: string;
    formats?: string[];
    label?: string;
    lastSeason?: LadderPastSeason;
    lost?: number;
    mythicRating?: number;
    mythicStep?: number;
    nextRewardCoins?: number;
    nextRewardPacks?: number;
    nextRewardRank?: string;
    nextRewardToken?: boolean;
    peakLabel?: string;
    peakStep?: number;
    pips?: number;
    pipsPerTier?: number;
    playing?: boolean;
    playingGameId?: string;
    playingTableId?: string;
    prefs?: LadderPrefs;
    promotionNext?: boolean;
    promotionTarget?: string;
    queue?: string;
    rank?: string;
    recent?: LadderGame[];
    season?: number;
    seasonDaysLeft?: number;
    seasonEndPreview?: LadderSeasonEndPreview;
    seasonEnds?: number;
    seasonName?: string;
    seasons?: LadderPastSeason[];
    step?: number;
    streak?: number;
    tier?: number;
    won?: number;
}

export interface LargeMessage {
    at?: number;
    chars?: number;
    method?: string;
    objectId?: string;
}

export interface Leaderboard {
    board?: string;
    entries?: LeaderboardEntry[];
    label?: string;
    mode?: string;
    scope?: string;
    total?: number;
    v1HigherIsBetter?: boolean;
    v1Label?: string;
    v2HigherIsBetter?: boolean;
    v2Label?: string;
    yours?: LeaderboardEntry;
}

export interface LeaderboardEntry {
    at?: number;
    attempts?: number;
    detail?: string;
    rank?: number;
    user?: string;
    v1?: number;
    v2?: number;
    you?: boolean;
}

export interface LeagueCraft {
    affordable?: boolean;
    coins?: number;
    common?: number;
    copies?: number;
    mythic?: number;
    rare?: number;
    uncommon?: number;
    unknown?: string[];
}

export interface LeagueDeck {
    cards?: number;
    craft?: LeagueCraft;
    deck?: DeckCardLists;
    format?: string;
    id?: string;
    illegal?: string[];
    missing?: string[];
    name?: string;
    updated?: number;
}

export interface LeagueFormat {
    decks?: number;
    format?: string;
    mixed?: boolean;
    startPacks?: number;
    started?: boolean;
    starterCount?: number;
    starters?: LeagueStarter[];
    tokens?: number;
}

export interface LeaguePack {
    cards?: CareerCard[];
    format?: string;
    paidWith?: string;
    profile?: CareerProfile;
    setCode?: string;
    tokens?: number;
    wildcard?: string;
}

export interface LeagueSet {
    cover?: CareerCover;
    name?: string;
    releaseDate?: string;
    setCode?: string;
}

export interface LeagueStart {
    decks?: LeagueDeck[];
    format?: string;
    packs?: number;
    state?: LeagueState;
    wildcards?: Wildcards;
}

export interface LeagueStarter {
    cards?: number;
    colors?: string;
    id?: string;
    name?: string;
}

export interface LeagueState {
    coins?: number;
    first?: boolean;
    formats?: LeagueFormat[];
    packPrice?: number;
    packTokens?: number;
    startWildcards?: Wildcards;
    wildcards?: Wildcards;
}

export interface LimitedShape {
    draftRewards?: number[];
    games?: number;
    id?: string;
    losses?: number;
    name?: string;
    sealedRewards?: number[];
    text?: string;
    wins?: number;
}

export interface LookedAtView extends Serializable {
    cards?: { [index: string]: SimpleCardView };
    name?: string;
}

export interface MageInt extends Serializable, Copyable<MageInt> {
    baseValue?: number;
    boostedValue?: number;
    cardValue?: string;
    modifiedBaseValue?: number;
}

export interface MageVersion extends Serializable, Comparable<MageVersion> {
    buildTime?: string;
    major?: number;
    minor?: number;
    release?: number;
    releaseInfo?: string;
}

export interface MaintenancePlan {
    announcedAt?: number;
    by?: string;
    message?: string;
    restartWhenIdle?: boolean;
    startsAt?: number;
}

export interface ManaPoolView extends Serializable {
    black?: number;
    blue?: number;
    colorless?: number;
    green?: number;
    red?: number;
    white?: number;
}

export interface MatchView extends Serializable {
    deckType?: string;
    endTime?: DateAsNumber;
    gameType?: string;
    games?: string[];
    isTournament?: boolean;
    matchId?: string;
    matchName?: string;
    players?: string;
    rated?: boolean;
    replayAvailable?: boolean;
    result?: string;
    startTime?: DateAsNumber;
    tableId?: string;
}

export interface MetaDeck {
    boss?: boolean;
    colors?: string;
    deckType?: string;
    file?: string;
    format?: string;
    formatName?: string;
    gameType?: string;
    name?: string;
    pilot?: string;
    tier?: number;
}

export interface MetaFormat {
    decks?: MetaDeck[];
    id?: string;
    name?: string;
    snapshot?: string;
}

export interface MultiAmountMessage extends Serializable, Copyable<MultiAmountMessage> {
    defaultValue?: number;
    max?: number;
    message?: string;
    min?: number;
}

export interface ObjectColor extends Serializable, Copyable<ObjectColor>, Comparable<ObjectColor> {
    black?: boolean;
    blue?: boolean;
    green?: boolean;
    red?: boolean;
    white?: boolean;
}

export interface OidcLogout {
    expired?: boolean;
    state?: string;
    url?: string;
}

export interface OidcSignInResult {
    idTokenRef?: string;
    nameProblem?: string;
    rememberToken?: string;
    resume?: string;
    suggestedName?: string;
    userName?: string;
}

export interface PaidGame {
    at?: number;
    coins?: number;
    gameKey?: string;
    kind?: string;
    reason?: string;
    revoked?: boolean;
    won?: boolean;
    xp?: number;
}

export interface PairAdvice {
    bombs?: string[];
    colors?: string;
    curve?: number[];
    deck?: DeckCardInfo[];
    playables?: number;
    reasons?: string[];
    removal?: number;
    removalNames?: string[];
    score?: number;
}

export interface Payment {
    account?: string;
    amountCents?: number;
    currency?: string;
    fromName?: string;
    id?: number;
    isPublic?: boolean;
    kind?: string;
    linkedBy?: string;
    message?: string;
    provider?: string;
    providerId?: string;
    receivedAt?: number;
    revoked?: boolean;
    revokedReason?: string;
    sponsorId?: number;
    tier?: string;
}

export interface PermanentView extends CardView {
    attachedControllerDiffers?: boolean;
    attachedTo?: string;
    attachedToPermanent?: boolean;
    attachments?: string[];
    cloaked?: boolean;
    controlled?: boolean;
    copy?: boolean;
    damage?: number;
    disguised?: boolean;
    flipped?: boolean;
    manifested?: boolean;
    morphed?: boolean;
    mutateView?: { [index: string]: CardView };
    mutated?: boolean;
    nameController?: string;
    nameOwner?: string;
    original?: CardView;
    phasedIn?: boolean;
    roomLeftDoor?: string;
    roomLeftUnlocked?: boolean;
    roomRightDoor?: string;
    roomRightUnlocked?: boolean;
    summoningSickness?: boolean;
    tapped?: boolean;
}

export interface Personality extends Serializable {
    aggression?: number;
    patience?: number;
    risk?: number;
}

export interface PickRecord {
    best?: string;
    chosen?: string;
    grade?: string;
    note?: string;
    pick?: number;
    round?: number;
}

export interface PlaneView extends CommandObjectView, Serializable {
    expansionSetCode?: string;
    id?: string;
    imageFileName?: string;
    imageNumber?: number;
    name?: string;
    playableStats?: PlayableObjectStats;
    rules?: string[];
}

export interface PlayableObjectRecord extends Serializable, Copyable<PlayableObjectRecord> {
    id?: string;
    value?: string;
}

export interface PlayableObjectStats extends Serializable, Copyable<PlayableObjectStats> {
    basicCastAbilities?: PlayableObjectRecord[];
    basicManaAbilities?: PlayableObjectRecord[];
    basicPlayAbilities?: PlayableObjectRecord[];
    other?: PlayableObjectRecord[];
}

export interface PlayableObjectsList extends Serializable, Copyable<PlayableObjectsList> {
    objects?: { [index: string]: PlayableObjectStats };
}

export interface PlayerEmote extends Serializable {
    emote?: string;
    gameId?: string;
    player?: string;
}

export interface PlayerLook {
    arrow?: string;
    avatar?: string;
    badges?: string[];
    cardStyleFinishes?: { [index: string]: string };
    cardStyles?: { [index: string]: string };
    cloth?: string;
    commandFrame?: string;
    deckTokens?: { [index: string]: string };
    flair?: string;
    frame?: string;
    lands?: string;
    level?: number;
    name?: string;
    pet?: string;
    petStyle?: string;
    petTier?: number;
    sleeve?: string;
    spark?: string;
    stamp?: string;
    title?: string;
    tokens?: { [index: string]: string };
}

export interface PlayerReport {
    closedAt?: number;
    createdAt?: number;
    details?: string;
    gameId?: string;
    id?: number;
    open?: boolean;
    reason?: string;
    reported?: string;
    reporter?: string;
    resolution?: string;
}

export interface PlayerView extends Serializable {
    attachments?: string[];
    battlefield?: { [index: string]: PermanentView };
    bufferTimeLeft?: number;
    commandList?: CommandObjectView[];
    controlled?: boolean;
    counters?: CounterView[];
    designationNames?: string[];
    exile?: { [index: string]: CardView };
    graveyard?: { [index: string]: CardView };
    handCount?: number;
    hasLeft?: boolean;
    hasPriority?: boolean;
    helperCards?: { [index: string]: CardView };
    initiative?: boolean;
    isActive?: boolean;
    isHuman?: boolean;
    libraryCards?: { [index: string]: number };
    libraryCount?: number;
    life?: number;
    manaPool?: ManaPoolView;
    monarch?: boolean;
    name?: string;
    passedAllTurns?: boolean;
    passedTurn?: boolean;
    passedUntilEndOfTurn?: boolean;
    passedUntilEndStepBeforeMyTurn?: boolean;
    passedUntilNextMain?: boolean;
    passedUntilStackResolved?: boolean;
    playerId?: string;
    priorityTimeLeftSecs?: number;
    priorityTimeSavedTimeMs?: number;
    sideboard?: { [index: string]: CardView };
    statesSavedSize?: number;
    timerActive?: boolean;
    topCard?: CardView;
    userData?: UserData;
    wins?: number;
    winsNeeded?: number;
}

export interface PresenceStatus {
    status?: string;
}

export interface Puzzle extends Serializable {
    firstTurn?: string;
    hint?: string;
    id?: string;
    name?: string;
    objective?: string;
    opponent?: CareerPuzzleSide;
    protect?: string;
    series?: string;
    text?: string;
    you?: CareerPuzzleSide;
}

export interface PuzzleExport {
    left?: string[];
    puzzle?: Puzzle;
}

export interface ReplayInfo {
    batchOwner?: string;
    deckType?: string;
    endedAt?: number;
    events?: number;
    gameId?: string;
    gameType?: string;
    players?: ReplayPlayer[];
    result?: string;
    startedAt?: number;
    tableId?: string;
    tableName?: string;
    truncated?: boolean;
    turns?: number;
    version?: number;
}

export interface ReplayPlayer {
    human?: boolean;
    name?: string;
}

export interface RevealedView extends Serializable {
    cards?: { [index: string]: CardView };
    name?: string;
}

export interface RoomUsersView extends Serializable {
    numberActiveGames?: number;
    numberGameThreads?: number;
    numberMaxGames?: number;
    usersView?: UsersView[];
}

export interface RoundView extends Serializable {
    games?: TournamentGameView[];
}

export interface RustAiStats {
    answered?: number;
    finished?: number;
    logLinesCompared?: number;
    logLinesDiffering?: number;
    promptsCompared?: number;
    promptsDiffering?: number;
    started?: number;
    stopped?: number;
    viewsCompared?: number;
    viewsDiffering?: number;
}

export interface SeatView extends Serializable {
    constructedRating?: number;
    flagName?: string;
    generalRating?: number;
    history?: string;
    limitedRating?: number;
    playerId?: string;
    playerName?: string;
    playerType?: PlayerType;
}

export interface SelectableObjectView {
}

export interface SelfPlayChunk {
    at?: number;
    chunk?: string;
    games?: number;
    job?: string;
    outcome?: string;
    reason?: string;
    seconds?: number;
}

export interface SelfPlayHour {
    chunksDone?: number;
    chunksStopped?: number;
    games?: number;
    start?: number;
}

export interface SelfPlayJob {
    id?: string;
    image?: string;
    seedBase?: number;
    tag?: number;
}

export interface SelfPlayRound {
    accepted?: boolean;
    elo?: string;
    remoteGames?: number;
    round?: number;
    selfplaySeconds?: number;
    sprtSeconds?: number;
    trainSeconds?: number;
}

export interface SelfPlaySettings {
    at?: number;
    by?: string;
    chunkGames?: number;
    cpuMax?: number;
    gamesMax?: number;
    jobs?: number;
    paused?: boolean;
    quietUtc?: string;
}

export interface SelfPlayTotals {
    chunksDone?: number;
    chunksStopped?: number;
    games?: number;
}

export interface SelfPlayTrainer {
    at?: number;
    history?: SelfPlayRound[];
    localGames?: number;
    phase?: string;
    remoteGames?: number;
    round?: number;
    rounds?: number;
    run?: string;
}

export interface ImageWarmStatus {
    available?: boolean;
    bytes?: number;
    cached?: number;
    catalogCards?: number;
    deckCards?: number;
    done?: number;
    failed?: number;
    fetched?: number;
    finishedAt?: number | null;
    lastError?: string | null;
    lastRunAt?: number | null;
    missing?: number;
    nightly?: boolean;
    phase?: string;
    rate?: number;
    running?: boolean;
    scope?: string;
    sizes?: string[];
    startedAt?: number | null;
    total?: number;
}

export interface SelfPlayView {
    chunksDone24h?: number;
    chunksStopped24h?: number;
    chunksWaiting?: number;
    console?: SelfPlaySettings;
    detail?: string;
    effective?: SelfPlaySettings;
    games24h?: number;
    games7d?: number;
    hours?: SelfPlayHour[];
    installed?: boolean;
    job?: SelfPlayJob;
    recent?: SelfPlayChunk[];
    running?: boolean;
    seconds24h?: number;
    spoolMb?: number;
    state?: string;
    totals?: SelfPlayTotals;
    trainer?: SelfPlayTrainer;
    updatedAt?: number;
}

export interface Serializable {
}

export interface ServerInfo {
    access?: string;
    accounts?: boolean;
    career?: boolean;
    commit?: string;
    contactEmail?: string;
    deckSync?: boolean;
    gamesRunning?: number;
    gamesWaiting?: number;
    github?: boolean;
    mail?: boolean;
    maintenanceAt?: number;
    maintenanceMessage?: string;
    maxGames?: number;
    maxPasswordLength?: number;
    maxUserNameLength?: number;
    minPasswordLength?: number;
    minUserNameLength?: number;
    notice?: string;
    oidc?: boolean;
    oidcName?: string;
    oidcOnly?: boolean;
    ownerPending?: boolean;
    registration?: string;
    rustEngine?: boolean;
    serverName?: string;
    sharedDecks?: boolean;
    signOn?: string;
    signOnOnly?: boolean;
    support?: boolean;
    testMode?: boolean;
    turnstileSiteKey?: string;
    version?: string;
}

export interface ServerSetting {
    changed?: boolean;
    changedAt?: number;
    changedBy?: string;
    configValue?: string;
    locked?: string;
    name?: string;
    value?: string;
}

export interface ServerSettings {
    discordLobby?: boolean;
    discordStaff?: boolean;
    maintenance?: MaintenancePlan;
    settings?: ServerSetting[];
}

export interface ServerState extends Serializable {
    cardsContentVersion?: number;
    deckTypes?: string[];
    draftCubes?: string[];
    expansionsContentVersion?: number;
    gameTypes?: GameTypeView[];
    playerTypes?: PlayerType[];
    testMode?: boolean;
    tournamentTypes?: TournamentTypeView[];
    version?: MageVersion;
}

export interface ServerStats {
    activeGames?: number;
    backup?: BackupRun;
    bridge?: BridgeSnapshot;
    commit?: string;
    disk?: Disk;
    heapMax?: number;
    heapUsed?: number;
    maintenance?: MaintenancePlan;
    now?: number;
    processCpu?: number;
    processors?: number;
    rustAi?: RustAiStats;
    systemLoad?: number;
    tables?: number;
    threads?: number;
    uptimeMillis?: number;
    usersOnline?: number;
    version?: string;
}

export interface SharedDeck {
    cardCount?: number;
    colors?: string;
    coverCardNumber?: string;
    coverName?: string;
    coverSetCode?: string;
    data?: string;
    deckId?: string;
    format?: string;
    mine?: boolean;
    name?: string;
    owner?: string;
    sharedAt?: number;
    sideboardCount?: number;
    updatedAt?: number;
}

export interface SimpleCardView extends Serializable, SelectableObjectView {
    cardNumber?: string;
    expansionSetCode?: string;
    gameObject?: boolean;
    id?: string;
    isChoosable?: boolean;
    isSelected?: boolean;
    playableStats?: PlayableObjectStats;
    usesVariousArt?: boolean;
}

export interface SkipPrioritySteps extends Serializable {
    beforeCombat?: boolean;
    draw?: boolean;
    endOfCombat?: boolean;
    endOfTurn?: boolean;
    main1?: boolean;
    main2?: boolean;
    upkeep?: boolean;
}

export interface SoloSave {
    career?: boolean;
    created?: number;
    gameType?: string;
    id?: string;
    kind?: string;
    opponents?: string;
    running?: boolean;
    title?: string;
    turn?: number;
    updated?: number;
}

export interface SoloTable {
    tableId?: string;
}

export interface SoloTurn {
    active?: string;
    at?: number;
    turn?: number;
}

export interface StackAbilityView extends CardView {
    sourceCard?: CardView;
}

export interface StaffList {
    accounts?: boolean;
    members?: StaffMember[];
    owner?: string;
}

export interface StaffMe {
    actor?: string;
    role?: string;
}

export interface StaffMember {
    grantedAt?: number;
    grantedBy?: string;
    key?: string;
    name?: string;
    role?: string;
}

export interface StaffResetCode {
    code?: string;
    email?: string;
    emailed?: boolean;
    expiresAt?: number;
}

export interface StartOptions {
    ascension?: number;
    cubeCards?: string[];
    cubeId?: string;
    mode?: string;
    planeChase?: boolean;
    seed?: string;
    setCode?: string;
    variant?: string;
}

export interface SupportLedger {
    goalCents?: number;
    month?: string;
    monthCents?: number;
    otherCurrencies?: string[];
    payments?: Payment[];
    supporters?: number;
    unmatched?: number;
}

export interface SupportPerk {
    grantedAt?: number;
    item?: string;
    kind?: string;
}

export interface SupportStatus {
    costs?: string[];
    enabled?: boolean;
    goalCents?: number;
    kofiUrl?: string;
    monthCents?: number;
    monthLabel?: string;
    publicSupporters?: string[];
    sponsorsUrl?: string;
    supporters?: number;
    you?: SupportYou;
}

export interface SupportYou {
    code?: string;
    notice?: boolean;
    perks?: SupportPerk[];
    since?: number;
    supporter?: boolean;
    wall?: boolean;
}

export interface TableClientMessage extends Serializable {
    currentTableId?: string;
    deck?: DeckView;
    flag?: boolean;
    gameId?: string;
    parentTableId?: string;
    playerId?: string;
    roomId?: string;
    time?: number;
}

export interface TableView extends Serializable {
    additionalInfoFull?: string;
    additionalInfoShort?: string;
    controllerName?: string;
    createTime?: DateAsNumber;
    deckType?: string;
    gameType?: string;
    games?: string[];
    isTournament?: boolean;
    limited?: boolean;
    minimumRating?: string;
    passworded?: boolean;
    quitRatio?: string;
    rated?: boolean;
    seats?: SeatView[];
    seatsInfo?: string;
    skillLevel?: SkillLevel;
    spectatorsAllowed?: boolean;
    tableId?: string;
    tableName?: string;
    tableState?: TableState;
    tableStateText?: string;
}

export interface TimedTwist extends Serializable {
    card?: string;
    gainLife?: number;
    life?: number;
    message?: string;
    then?: CareerTwists;
    turn?: number;
    when?: string;
    who?: string;
}

export interface TournamentGameView extends Serializable {
    gameId?: string;
    matchId?: string;
    players?: string;
    result?: string;
    roundNum?: number;
    state?: string;
    tableId?: string;
}

export interface TournamentPlayerView extends Serializable, Comparable<any> {
    flagName?: string;
    history?: string;
    name?: string;
    points?: number;
    quit?: boolean;
    results?: string;
    state?: string;
}

export interface TournamentTypeView extends Serializable {
    cubeBooster?: boolean;
    draft?: boolean;
    elimination?: boolean;
    jumpstart?: boolean;
    limited?: boolean;
    maxPlayers?: number;
    minPlayers?: number;
    name?: string;
    numBoosters?: number;
    random?: boolean;
    reshuffled?: boolean;
    richMan?: boolean;
}

export interface TournamentView extends Serializable {
    constructionTime?: number;
    endTime?: DateAsNumber;
    players?: TournamentPlayerView[];
    rounds?: RoundView[];
    runningInfo?: string;
    serverTime?: DateAsNumber;
    startTime?: DateAsNumber;
    stepStartTime?: DateAsNumber;
    tournamentName?: string;
    tournamentState?: string;
    tournamentType?: string;
    watchingAllowed?: boolean;
}

export interface UpdateChange {
    sha?: string;
    title?: string;
    url?: string;
}

export interface UpdateJob {
    action?: string;
    by?: string;
    finishedAt?: number;
    from?: string;
    id?: string;
    message?: string;
    startedAt?: number;
    state?: string;
    step?: string;
    tag?: string;
}

export interface UpdateStatus {
    changes?: UpdateChange[];
    channel?: string;
    checkedAt?: number;
    commitsBehind?: number;
    currentCommit?: string;
    currentVersion?: string;
    enabled?: boolean;
    error?: string;
    latestCommit?: string;
    latestVersion?: string;
    notesUrl?: string;
    published?: boolean;
    serverImage?: string;
    sourceRepo?: string;
    updateAvailable?: boolean;
    updater?: UpdaterInfo;
    webImage?: string;
}

export interface UpdaterInfo {
    busy?: boolean;
    current?: string;
    job?: UpdateJob;
    log?: string[];
    previous?: string;
    problem?: string;
    ready?: boolean;
    running?: boolean;
    version?: string;
}

export interface UserData extends Serializable {
    allowRequestShowHandCards?: boolean;
    askMoveToGraveOrder?: boolean;
    autoOrderTrigger?: boolean;
    autoTargetLevel?: number;
    avatarId?: number;
    confirmEmptyManaPool?: boolean;
    constructedRating?: number;
    fastResolveStack?: boolean;
    flagName?: string;
    generalRating?: number;
    groupId?: number;
    limitedRating?: number;
    manaPoolAutomatic?: boolean;
    manaPoolAutomaticRestricted?: boolean;
    matchHistory?: string;
    matchQuitRatio?: number;
    passPriorityActivation?: boolean;
    passPriorityCast?: boolean;
    requestedHandPlayersList?: { [index: string]: string[] };
    tourneyHistory?: string;
    tourneyQuitRatio?: number;
    useFirstManaAbility?: boolean;
    useRustEngine?: boolean;
    useSameSettingsForReplacementEffects?: boolean;
    userIdStr?: string;
    userSkipPrioritySteps?: UserSkipPrioritySteps;
}

export interface UserRequestMessage extends Serializable {
    button1Action?: PlayerAction;
    button1Text?: string;
    button2Action?: PlayerAction;
    button2Text?: string;
    button3Action?: PlayerAction;
    button3Text?: string;
    gameId?: string;
    matchId?: string;
    message?: string;
    relatedUserId?: string;
    relatedUserName?: string;
    roomId?: string;
    tableId?: string;
    title?: string;
    tournamentId?: string;
    windowSizeRatio?: number;
}

export interface UserSkipPrioritySteps extends Serializable {
    opponentTurn?: SkipPrioritySteps;
    stopOnAllEndPhases?: boolean;
    stopOnAllMainPhases?: boolean;
    stopOnDeclareAttackers?: boolean;
    stopOnDeclareBlockersWithAnyPermanents?: boolean;
    stopOnDeclareBlockersWithZeroPermanents?: boolean;
    stopOnStackNewObjects?: boolean;
    yourTurn?: SkipPrioritySteps;
}

export interface UserView extends Serializable {
    clientVersion?: string;
    email?: string;
    gameInfo?: string;
    host?: string;
    lastActivity?: DateAsNumber;
    muteChatUntil?: DateAsNumber;
    sessionId?: string;
    timeConnected?: DateAsNumber;
    userIdStr?: string;
    userName?: string;
    userState?: string;
}

export interface UsersView extends Serializable {
    avatarId?: number;
    constructedRating?: number;
    flagName?: string;
    generalRating?: number;
    infoGames?: string;
    infoPing?: string;
    limitedRating?: number;
    matchHistory?: string;
    matchQuitRatio?: number;
    status?: string;
    tourneyHistory?: string;
    tourneyQuitRatio?: number;
    userName?: string;
}

export interface Wildcards {
    common?: number;
    mythic?: number;
    rare?: number;
    uncommon?: number;
}

export type AbilityType = "PLAY_LAND" | "SPELL" | "STATIC" | "EVASION" | "ACTIVATED_NONMANA" | "ACTIVATED_MANA" | "TRIGGERED_NONMANA" | "TRIGGERED_MANA" | "SPECIAL_ACTION" | "SPECIAL_MANA_PAYMENT";

export type AdviceKind = "PLAY" | "PASS" | "ATTACK" | "NO_ATTACK" | "BLOCK" | "NO_BLOCK" | "NONE";

export type ArtRect = "NORMAL" | "RETRO" | "AFTERMATH_TOP" | "AFTERMATH_BOTTOM" | "SPLIT_LEFT" | "SPLIT_RIGHT" | "SPLIT_FUSED" | "FULL_LENGTH_LEFT" | "FULL_LENGTH_RIGHT";

export type CardType = "ARTIFACT" | "BATTLE" | "CONSPIRACY" | "CREATURE" | "DUNGEON" | "ENCHANTMENT" | "INSTANT" | "LAND" | "PHENOMENON" | "PLANE" | "PLANESWALKER" | "SCHEME" | "SORCERY" | "KINDRED" | "VANGUARD";

export type ChoiceHintType = "TEXT" | "CARD" | "CARD_DUNGEON" | "GAME_OBJECT";

export type DateAsNumber = number;

export type FrameStyle = "M15_NORMAL" | "BFZ_FULL_ART_BASIC" | "KLD_INVENTION" | "ZEN_FULL_ART_BASIC" | "MPRP_FULL_ART_BASIC" | "MPOP_FULL_ART_BASIC" | "UNH_FULL_ART_BASIC" | "UGL_FULL_ART_BASIC" | "UST_FULL_ART_BASIC" | "ANA_FULL_ART_BASIC" | "LEA_ORIGINAL_DUAL_LAND_ART_BASIC" | "RETRO";

export type GameEventKind = "DAMAGE" | "LIFE_GAIN" | "LIFE_LOSS" | "ZONE" | "COUNTERS_ADDED" | "COUNTERS_REMOVED" | "TAP" | "UNTAP" | "CAST" | "ATTACK" | "BLOCK" | "DRAW" | "TOKEN";

export type MageObjectType = "ABILITY_STACK_FROM_CARD" | "ABILITY_STACK_FROM_TOKEN" | "CARD" | "COPY_CARD" | "TOKEN" | "SPELL" | "PERMANENT" | "DUNGEON" | "EMBLEM" | "COMMANDER" | "DESIGNATION" | "PLANE" | "NULL";

export type ManaType = "BLACK" | "BLUE" | "GREEN" | "RED" | "WHITE" | "GENERIC" | "COLORLESS";

export type MatchBufferTime = "NONE" | "SEC__01" | "SEC__02" | "SEC__03" | "SEC__05" | "SEC__10" | "SEC__15" | "SEC__20" | "SEC__25" | "SEC__30";

export type MatchTimeLimit = "NONE" | "MIN___5" | "MIN__10" | "MIN__15" | "MIN__20" | "MIN__25" | "MIN__30" | "MIN__35" | "MIN__40" | "MIN__45" | "MIN__50" | "MIN__55" | "MIN__60" | "MIN__90" | "MIN_120";

export type MessageColor = "BLACK" | "RED" | "GREEN" | "BLUE" | "ORANGE" | "YELLOW";

export type MessageType = "USER_INFO" | "STATUS" | "GAME" | "TALK" | "WHISPER_FROM" | "WHISPER_TO";

export type MulliganType = "GAME_DEFAULT" | "VANCOUVER" | "PARIS" | "LONDON" | "SMOOTHED_LONDON" | "CANADIAN_HIGHLANDER";

export type MultiplayerAttackOption = "MULTIPLE" | "LEFT" | "RIGHT";

export type PhaseStep = "UNTAP" | "UPKEEP" | "DRAW" | "PRECOMBAT_MAIN" | "BEGIN_COMBAT" | "DECLARE_ATTACKERS" | "DECLARE_BLOCKERS" | "FIRST_COMBAT_DAMAGE" | "COMBAT_DAMAGE" | "END_COMBAT" | "POSTCOMBAT_MAIN" | "END_TURN" | "CLEANUP";

export type PlayerAction = "PASS_PRIORITY_UNTIL_MY_NEXT_TURN" | "PASS_PRIORITY_UNTIL_TURN_END_STEP" | "PASS_PRIORITY_UNTIL_NEXT_MAIN_PHASE" | "PASS_PRIORITY_UNTIL_NEXT_TURN" | "PASS_PRIORITY_UNTIL_NEXT_TURN_SKIP_STACK" | "PASS_PRIORITY_UNTIL_STACK_RESOLVED" | "PASS_PRIORITY_UNTIL_END_STEP_BEFORE_MY_NEXT_TURN" | "PASS_PRIORITY_CANCEL_ALL_ACTIONS" | "TRIGGER_AUTO_ORDER_ABILITY_FIRST" | "TRIGGER_AUTO_ORDER_NAME_FIRST" | "TRIGGER_AUTO_ORDER_ABILITY_LAST" | "TRIGGER_AUTO_ORDER_NAME_LAST" | "TRIGGER_AUTO_ORDER_RESET_ALL" | "ROLLBACK_TURNS" | "UNDO" | "CONCEDE" | "MANA_AUTO_PAYMENT_ON" | "MANA_AUTO_PAYMENT_OFF" | "MANA_AUTO_PAYMENT_RESTRICTED_ON" | "MANA_AUTO_PAYMENT_RESTRICTED_OFF" | "USE_FIRST_MANA_ABILITY_ON" | "USE_FIRST_MANA_ABILITY_OFF" | "RESET_AUTO_SELECT_REPLACEMENT_EFFECTS" | "REVOKE_PERMISSIONS_TO_SEE_HAND_CARDS" | "REQUEST_PERMISSION_TO_SEE_HAND_CARDS" | "REQUEST_PERMISSION_TO_ROLLBACK_TURN" | "ADD_PERMISSION_TO_SEE_HAND_CARDS" | "ADD_PERMISSION_TO_ROLLBACK_TURN" | "DENY_PERMISSION_TO_ROLLBACK_TURN" | "PERMISSION_REQUESTS_ALLOWED_ON" | "PERMISSION_REQUESTS_ALLOWED_OFF" | "REQUEST_AUTO_ANSWER_ID_YES" | "REQUEST_AUTO_ANSWER_ID_NO" | "REQUEST_AUTO_ANSWER_TEXT_YES" | "REQUEST_AUTO_ANSWER_TEXT_NO" | "REQUEST_AUTO_ANSWER_RESET_ALL" | "CLIENT_DOWNLOAD_SYMBOLS" | "CLIENT_QUIT_TOURNAMENT" | "CLIENT_QUIT_DRAFT_TOURNAMENT" | "CLIENT_CONCEDE_GAME" | "CLIENT_CONCEDE_MATCH" | "CLIENT_STOP_WATCHING" | "CLIENT_DISCONNECT_FULL" | "CLIENT_DISCONNECT_KEEP_GAMES" | "CLIENT_EXIT_FULL" | "CLIENT_EXIT_KEEP_GAMES" | "CLIENT_REMOVE_TABLE" | "CLIENT_DOWNLOAD_CARD_IMAGES" | "CLIENT_RECONNECT" | "CLIENT_REPLAY_ACTION" | "HOLD_PRIORITY" | "UNHOLD_PRIORITY" | "VIEW_LIMITED_DECK" | "VIEW_SIDEBOARD" | "TOGGLE_RECORD_MACRO";

export type PlayerType = "HUMAN" | "COMPUTER_DRAFT_BOT" | "COMPUTER_MONTE_CARLO" | "COMPUTER_MAD";

export type RangeOfInfluence = "ONE" | "TWO" | "ALL";

export type Rarity = "LAND" | "COMMON" | "UNCOMMON" | "RARE" | "MYTHIC" | "SPECIAL" | "BONUS";

export type SkillLevel = "BEGINNER" | "CASUAL" | "SERIOUS";

export type SoundToPlay = "PlayerLeft" | "PlayerQuitTournament" | "PlayerSubmittedDeck" | "PlayerWhispered";

export type SubType = "ADVENTURE" | "ARCANE" | "LESSON" | "OMEN" | "TRAP" | "VENGEANCE" | "SIEGE" | "FOREST" | "ISLAND" | "MOUNTAIN" | "PLAINS" | "SWAMP" | "CAVE" | "DESERT" | "DIMENSION" | "GATE" | "LAIR" | "LOCUS" | "MINE" | "PLANET" | "POWER_PLANT" | "SPHERE" | "TOWER" | "TOWN" | "URZAS" | "AURA" | "BACKGROUND" | "CARTOUCHE" | "CASE" | "CLASS" | "CURSE" | "PLAN" | "ROLE" | "ROOM" | "RUNE" | "SAGA" | "SHARD" | "SHRINE" | "ATTRACTION" | "BLOOD" | "BOBBLEHEAD" | "BOOK" | "CLUE" | "COMMUNICATOR" | "CONTRAPTION" | "EQUIPMENT" | "FOOD" | "FORTIFICATION" | "GOLD" | "HEARTWOOD" | "INCUBATOR" | "INFINITY" | "JUNK" | "LANDER" | "MAP" | "MUTAGEN" | "POWERSTONE" | "SPACECRAFT" | "STONE" | "TREASURE" | "VEHICLE" | "VIBRANIUM" | "ADVISOR" | "AENAR" | "AETHERBORN" | "ALIEN" | "ALLY" | "ANDORIAN" | "ANDROID" | "ANGEL" | "ANTELOPE" | "ANZELLAN" | "APE" | "AQUALISH" | "ARCHER" | "ARCHON" | "ARCONA" | "ARMADILLO" | "ARMY" | "ARTIFICER" | "ASSASSIN" | "ASSEMBLY_WORKER" | "ASTARTES" | "ATAT" | "ATHLETE" | "ATOG" | "AUROCHS" | "AUTOBOT" | "AVATAR" | "AZRA" | "BADGER" | "BAJORAN" | "BALLOON" | "BARABEL" | "BARBARIAN" | "BARD" | "BASILISK" | "BAT" | "BEAR" | "BEAST" | "BEAVER" | "BEEBLE" | "BEHOLDER" | "BERSERKER" | "BETAZOID" | "BIRD" | "BISON" | "BITH" | "BLINKMOTH" | "BOAR" | "BOLIAN" | "BORG" | "BRAINIAC" | "BRIKAR" | "BRINGER" | "BRUSHWAGG" | "CTAN" | "CAITIAN" | "CALAMARI" | "CAMARID" | "CAMEL" | "CAPYBARA" | "CARDASSIAN" | "CARIBOU" | "CARRIER" | "CAT" | "CENTAUR" | "CEREAN" | "CHILD" | "CHIMERA" | "CHISS" | "CITIZEN" | "CLAMFOLK" | "CLERIC" | "CLOWN" | "COCKATRICE" | "CONSTRUCT" | "COW" | "COWARD" | "COYOTE" | "CRAB" | "CROCODILE" | "CROLUTE" | "CUSTODES" | "CYBERMAN" | "CYBORG" | "CYCLOPS" | "DALEK" | "DATHOMIRIAN" | "DAUTHI" | "DEMIGOD" | "DEMON" | "DENOBULAN" | "DESERTER" | "DETECTIVE" | "DEVIL" | "DINOSAUR" | "DJINN" | "DOCTOR" | "DOG" | "DRAGON" | "DRAKE" | "DREADNOUGHT" | "DRIX" | "DROID" | "DRONE" | "DRUID" | "DRYAD" | "DWARF" | "ECHIDNA" | "EDOSIAN" | "EFREET" | "EGG" | "EL_AURIAN" | "ELDER" | "ELDRAZI" | "ELEMENTAL" | "ELEPHANT" | "ELF" | "ELK" | "EMPLOYEE" | "ETERNAL" | "EWOK" | "EXPANSION_SYMBOL" | "EXCALBIAN" | "EYE" | "FAERIE" | "FERENGI" | "FERRET" | "FISH" | "FLAGBEARER" | "FOX" | "FRACTAL" | "FROG" | "FUNGUS" | "GAMER" | "GAMMA" | "GAMORREAN" | "GAND" | "GARGOYLE" | "GERM" | "GIANT" | "GIRAFFE" | "GITH" | "GLIMMER" | "GNOLL" | "GNOME" | "GOAT" | "GOBLIN" | "GOD" | "GOLEM" | "GORGON" | "GORN" | "GRAVEBORN" | "GREMLIN" | "GRIFFIN" | "GUEST" | "GUNGAN" | "HAG" | "HALFLING" | "HAMSTER" | "HARPY" | "HEDGEHOG" | "HELLION" | "HERO" | "HIPPO" | "HIPPOGRIFF" | "HIROGEN" | "HOMARID" | "HOMUNCULUS" | "HORROR" | "HORSE" | "HUMAN" | "HUNTER" | "HUTT" | "HYDRA" | "HYENA" | "ILLUSION" | "ILLYRIAN" | "IMP" | "INCARNATION" | "INHUMAN" | "INKLING" | "INQUISITOR" | "INSECT" | "ITHORIAN" | "JACKAL" | "JAWA" | "JEDI" | "JELLYFISH" | "JEMHADAR" | "JUGGERNAUT" | "KALEESH" | "KANGAROO" | "KAVU" | "KELDOR" | "KELPIEN" | "KILLBOT" | "KIRIN" | "KITHKIN" | "KLINGON" | "KNIGHT" | "KOBOLD" | "KOORIVAR" | "KOR" | "KRAKEN" | "KREE" | "KWEJIAN" | "LADYOFPROPERETIQUETTE" | "LAMIA" | "LAMMASU" | "LANTHANITE" | "LEECH" | "LEMUR" | "LEVIATHAN" | "LHURGOYF" | "LICID" | "LIZARD" | "LLAMA" | "LOBSTER" | "MANTELLIAN" | "MANTICORE" | "MASTICORE" | "MEDUSAN" | "MELKOTIAN" | "MERCENARY" | "MERFOLK" | "METATHRAN" | "MINION" | "MINDLESS_ONE" | "MINOTAUR" | "MIRIALAN" | "MITE" | "MOLE" | "MONGER" | "MONGOOSE" | "MONK" | "MONKEY" | "MOOGLE" | "MOONFOLK" | "MOUNT" | "MOUSE" | "MUTANT" | "MYR" | "MYSTIC" | "NAKUHL" | "NAUTILUS" | "NAUTOLAN" | "NECRON" | "NEIMOIDIAN" | "NEPHILIM" | "NIGHTMARE" | "NIGHTSTALKER" | "NINJA" | "NOBLE" | "NOGGLE" | "NOMAD" | "NYMPH" | "OCAMPA" | "OCTOPUS" | "OFFICER" | "OGRE" | "OOZE" | "ORB" | "ORC" | "ORGG" | "ORION" | "ORTOLAN" | "OTTER" | "OUPHE" | "OX" | "OYSTER" | "PANGOLIN" | "PEASANT" | "PEGASUS" | "PENTAVITE" | "PERFORMER" | "PEST" | "PHELDDAGRIF" | "PHOENIX" | "PHYREXIAN" | "PILOT" | "PINCHER" | "PIRATE" | "PLANT" | "PLATYPUS" | "PORCUPINE" | "POSSUM" | "PRAETOR" | "PRIMARCH" | "PRISM" | "PROCESSOR" | "PUREBLOOD" | "Q" | "QU" | "QUARREN" | "RABBIT" | "RACCOON" | "RAIDER" | "RANGER" | "RAT" | "REBEL" | "REFLECTION" | "RHINO" | "RIGGER" | "ROBOT" | "RODIAN" | "ROGUE" | "ROMULAN" | "SABLE" | "SALAMANDER" | "SAMURAI" | "SAND" | "SAPROLING" | "SATYR" | "SCARECROW" | "SCIENTIST" | "SCION" | "SCORPION" | "SCOUT" | "SCULPTURE" | "SEAL" | "SERF" | "SERPENT" | "SERVO" | "SHADE" | "SHAMAN" | "SHAPESHIFTER" | "SHARK" | "SHEEP" | "SHIAR" | "SIREN" | "SITH" | "SKELETON" | "SKRULL" | "SKUNK" | "SLITH" | "SLIVER" | "SLOTH" | "SLUG" | "SNAIL" | "SNAKE" | "SOLDIER" | "SOLTARI" | "SORCERER" | "SPAWN" | "SPECTER" | "SPELLSHAPER" | "SPHINX" | "SPIDER" | "SPIKE" | "SPIRIT" | "SPLINTER" | "SPLITTER" | "SPONGE" | "SPY" | "SQUID" | "SQUIRREL" | "STARFISH" | "STARSHIP" | "SULLUSTAN" | "SURRAKAR" | "SURVIVOR" | "SYMBIOTE" | "SYNTH" | "TALAXIAN" | "TALOSIAN" | "TAMARIAN" | "TELLARITE" | "TENTACLE" | "TETRAVITE" | "THALAKOS" | "THOLIAN" | "THOPTER" | "THRULL" | "TIEFLING" | "TIME_LORD" | "TOSK" | "TOY" | "TRANDOSHAN" | "TREEFOLK" | "TRIBBLE" | "TRILL" | "TRILOBITE" | "TRISKELAVITE" | "TROLL" | "TROOPER" | "TURTLE" | "TUSKEN" | "TWILEK" | "TYRANID" | "UGNAUGHT" | "UNICORN" | "UTROM" | "VAMPIRE" | "VARMINT" | "VAU_NAKAT" | "VEDALKEN" | "VILLAIN" | "VOLVER" | "VORTA" | "VULCAN" | "WALL" | "WALRUS" | "WARLOCK" | "WARRIOR" | "WEASEL" | "WEEQUAY" | "WEIRD" | "WEREWOLF" | "WHALE" | "WIZARD" | "WOLF" | "WOLVERINE" | "WOMBAT" | "WOOKIEE" | "WORM" | "WRAITH" | "WURM" | "XINDI" | "YETI" | "ZABRAK" | "ZOMBIE" | "ZUBERA" | "AJANI" | "AMINATOU" | "ANGRATH" | "ARLINN" | "ARZAKON" | "ASHIOK" | "AURRA" | "BAHAMUT" | "BASRI" | "BOLAS" | "CALIX" | "CHANDRA" | "COMET" | "DACK" | "DAKKON" | "DARETTI" | "DAVRIEL" | "DELLIAN" | "DIHADA" | "DOMRI" | "DOOKU" | "DOVIN" | "DYFED" | "ELLYWICK" | "ELMINSTER" | "ELSPETH" | "ESTRID" | "FEROZ" | "FREYALISE" | "GARRUK" | "GIDEON" | "GREENSLEEVES" | "GRIST" | "GUFF" | "HUATLI" | "INZERVA" | "JACE" | "JARED" | "JAYA" | "JESKA" | "KAITO" | "KARN" | "KASMINA" | "KAYA" | "KIORA" | "KOTH" | "LILIANA" | "LOLTH" | "LUKE" | "LUKKA" | "MINSC" | "MORDENKAINEN" | "NAHIRI" | "NARSET" | "NIKO" | "NISSA" | "NIXILIS" | "OBI_WAN" | "OKO" | "QUINTORIUS" | "RAL" | "REY" | "ROWAN" | "SAHEELI" | "SAMUT" | "SARKHAN" | "SERRA" | "SIDIOUS" | "SIFA" | "SIVITRI" | "SNOKE" | "SORIN" | "SZAT" | "TAMIYO" | "TASHA" | "TEFERI" | "TEYO" | "TEZZERET" | "TIBALT" | "TYVAR" | "UGIN" | "URZA" | "VENSER" | "VIVIEN" | "VRASKA" | "VRONOS" | "WILL" | "WINDGRACE" | "WORZEL" | "WRENN" | "XENAGOS" | "YANGGU" | "YANLING" | "YODA" | "ZARIEL";

export type SuperType = "BASIC" | "ELITE" | "LEGENDARY" | "ONGOING" | "SNOW" | "WORLD";

export type TableState = "WAITING" | "READY_TO_START" | "STARTING" | "DRAFTING" | "CONSTRUCTING" | "DUELING" | "SIDEBOARDING" | "FINISHED";

export type TimingOption = "BEGINNER" | "REGULAR" | "PROFESSIONAL" | "NONE";

export type TurnPhase = "BEGINNING" | "PRECOMBAT_MAIN" | "COMBAT" | "POSTCOMBAT_MAIN" | "END";

export type Zone = "HAND" | "GRAVEYARD" | "LIBRARY" | "BATTLEFIELD" | "STACK" | "EXILED" | "ALL" | "OUTSIDE" | "COMMAND";
