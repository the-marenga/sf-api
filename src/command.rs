#![allow(deprecated)]
use enum_map::Enum;
use log::warn;
use num_derive::FromPrimitive;
use strum::EnumIter;

use crate::{
    PlayerId,
    gamestate::{
        ShopPosition,
        character::*,
        dungeons::{CompanionClass, Dungeon},
        event::*,
        fortress::*,
        guild::{Emblem, GuildSkill},
        idle::IdleBuildingType,
        items::*,
        legendary_dungeon::{
            DoorType, DungeonEffectType, GemOfFateType,
            LegendaryDungeonEventTheme, RPSChoice,
        },
        rewards::{WheelTurnType, WheelType},
        social::Relationship,
        underworld::*,
        unlockables::*,
    },
};

/// A command, that can be sent to the sf server
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Command {
    /// If there is a command you somehow know/reverse engineered, or need to
    /// extend the functionality of one of the existing commands, this is the
    /// command for you
    Custom {
        /// The thing in the command, that comes before the ':'
        cmd_name: String,
        /// The values this command gets as arguments. These will be joined
        /// with '/'
        arguments: Vec<String>,
    },
    /// Manually sends a login request to the server.
    /// **WARN:** The behavior for a credentials mismatch, with the
    /// credentials in the user is undefined. Use the login method instead
    /// for a safer abstraction
    #[deprecated = "Use the login method instead"]
    Login {
        /// The username of the player you are trying to login
        username: String,
        /// The sha1 hashed password of the player
        pw_hash: String,
        /// Honestly, I am not 100% sure what this is anymore, but it is
        /// related to the amount of times you have logged in. Might be useful
        /// for logging in again after error
        login_count: u32,
    },
    /// Manually sends a login request to the server.
    /// **WARN:** The behavior for a credentials mismatch, with the
    /// credentials in the user is undefined. Use the login method instead for
    /// a safer abstraction
    #[cfg(feature = "sso")]
    #[deprecated = "Use a login method instead"]
    SSOLogin {
        /// Identifies the S&F account, that has this character
        uuid: String,
        /// Identifies the specific character an account has
        character_id: String,
        /// The thing to authenticate with
        bearer_token: String,
    },
    /// Registers a new normal character in the server. I am not sure about the
    /// portrait, so currently this sets the same default portrait for every
    /// char
    #[deprecated = "Use the register method instead"]
    Register {
        /// The username of the new account
        username: String,
        /// The password of the new account
        password: String,
        /// The gender of the new character
        gender: Gender,
        /// The race of the new character
        race: Race,
        /// The class of the new character
        class: Class,
    },
    /// Updates the current state of the entire gamestate. Also notifies the
    /// guild, that the player is logged in. Should therefore be sent
    /// regularly
    Update,
    /// Queries 51 Hall of Fame entries starting from the top. Starts at 0
    ///
    /// **NOTE:** The server might return less than 51, if there is a "broken"
    /// player encountered. This is NOT a library bug, this is a S&F bug and
    /// will glitch out the UI, when trying to view the page in a browser.
    // I assume this is because the player name contains some invalid
    // character, because in the raw response string the last thing is a
    // half written username "e(" in this case. I would guess that they
    // were created before stricter input validation and never fixed. Might
    // be insightful in the future to use the sequential id lookup in the
    // playerlookat to see, if they can be viewed from there
    HallOfFamePage {
        /// The page of the Hall of Fame you want to query.
        ///
        /// 0 => rank(0..=50), 1 => rank(51..=101), ...
        page: usize,
    },
    /// Queries 51 Hall of Fame entries for the fortress starting from the top.
    /// Starts at 0
    HallOfFameFortressPage {
        /// The page of the Hall of Fame you want to query.
        ///
        /// 0 => rank(0..=50), 1 => rank(51..=101), ...
        page: usize,
    },
    /// Looks at a specific player. Ident is either their name, or `player_id`.
    /// The information about the player can then be found by using the
    /// lookup_* methods on `HallOfFames`
    ViewPlayer {
        /// Either the name, or the `playerid.to_string()`
        ident: String,
    },
    /// Buys a beer in the tavern
    BuyBeer,
    /// Starts one of the 3 tavern quests. **0,1,2**
    StartQuest {
        /// The position of the quest in the quest array
        quest_pos: usize,
        /// Has the player acknowledged, that their inventory is full and this
        /// may lead to the loss of an item?
        overwrite_inv: bool,
    },
    /// Cancels the currently running quest
    CancelQuest,
    /// Finishes the current quest, which starts the battle. This can be used
    /// with a `QuestSkip` to skip the remaining time
    FinishQuest {
        /// If this is `Some()`, it will use the selected skip to skip the
        /// remaining quest wait
        skip: Option<TimeSkip>,
    },
    /// Goes working for the specified amount of hours (1-10)
    StartWork {
        /// The amount of hours you want to work
        hours: u8,
    },
    /// Cancels the current guard job
    CancelWork,
    /// Collects the pay from the guard job
    FinishWork,
    /// Checks if the given name is still available to register
    CheckNameAvailable {
        /// The name to check
        name: String,
    },
    /// Buys a mount, if the player has enough silver/mushrooms
    BuyMount {
        /// The mount you want to buy
        mount: Mount,
    },
    /// Increases the given base attribute to the requested number. Should be
    /// `current + 1`
    IncreaseAttribute {
        /// The attribute you want to increase
        attribute: AttributeType,
        /// The value you increase it to. This should be `current + 1`
        increase_to: u32,
    },
    /// Removes the currently active potion 0,1,2
    RemovePotion {
        /// The position of the potion you want to remove
        pos: usize,
    },
    /// Queries the currently available enemies in the arena
    CheckArena,
    /// Fights the selected enemy. This should be used for both arena fights
    /// and normal fights. Note that this actually needs the name, not just the
    /// id
    Fight {
        /// The name of the player you want to fight
        name: String,
        /// If the arena timer has not elapsed yet, this will spend a mushroom
        /// and fight regardless. Currently the server ignores this and fights
        /// always, but the client sends the correctly set command, so you
        /// should too
        use_mushroom: bool,
    },
    /// Collects the current reward from the calendar
    CollectCalendar,
    /// Collects the current door from the advent calendar
    CollectAdventsCalendar,
    /// Queries information about another guild. The information can bet found
    /// in `hall_of_fames.other_guilds`
    ViewGuild {
        /// Either the id, or name of the guild you want to look at
        guild_ident: String,
    },
    /// Founds a new guild
    GuildFound {
        /// The name of the new guild you want to found
        name: String,
    },
    /// Invites a player with the given name into the players guild
    GuildInvitePlayer {
        /// The name of the player you want to invite
        name: String,
    },
    /// Kicks a player with the given name from the players guild
    GuildKickPlayer {
        /// The name of the guild member you want to kick
        name: String,
    },
    /// Promote a player from the guild into the leader role
    GuildSetLeader {
        /// The name of the guild member you want to set as the guild leader
        name: String,
    },
    /// Toggles a member between officer and normal member
    GuildToggleOfficer {
        /// The name of the player you want to toggle the officer status for
        name: String,
    },
    /// Loads a mushroom into the catapult
    GuildLoadMushrooms,
    /// Increases one of the guild skills by 1. Needs to know the current, not
    /// the new value for some reason
    GuildIncreaseSkill {
        /// The skill you want to increase
        skill: GuildSkill,
        /// The current value of the guild skill
        current: u16,
    },
    /// Joins the current ongoing attack
    GuildJoinAttack,
    /// Joins the defense of the guild
    GuildJoinDefense,
    /// Starts an attack in another guild
    GuildAttack {
        /// The name of the guild you want to attack
        guild: String,
    },
    /// Starts the next possible raid
    GuildRaid,
    /// Battles the enemy in the guildportal
    GuildPortalBattle,
    /// Fetch the fightable guilds
    GuildGetFightableTargets,
    /// Flushes the toilet
    ToiletFlush,
    /// Opens the toilet door for the first time.
    ToiletOpen,
    /// Drops an item from any player owned position into the toilet
    ToiletDrop {
        /// The position of the item, that you want to throw into the toilet.
        /// See [`PlayerItemPosition`] for how to obtain it
        item_pos: PlayerItemPosition,
    },
    /// Buys an item from the shop and puts it in the player owned position
    /// specified
    BuyShop {
        /// The position of the item you want to buy. You get this from
        /// `.iter()` on shop, or by constructing it yourself
        shop_pos: ShopPosition,
        /// The place where the new item should end up.
        /// See [`PlayerItemPosition`] for how to obtain it
        new_pos: PlayerItemPosition,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// Sells an item from a player owned position. To make this more
    /// convenient, this picks a shop&item position to sell to for you
    SellShop {
        /// The position of the item you want to sell in the shop.
        /// See [`PlayerItemPosition`] for how to obtain it
        item_pos: PlayerItemPosition,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// Moves an item from one player owned position to another
    PlayerItemMove {
        /// The position that you want to move the item from.
        /// See [`PlayerItemPosition`] for how to obtain it
        from: PlayerItemPosition,
        /// The position that you want to move the item to.
        /// See [`PlayerItemPosition`] for how to obtain it
        to: PlayerItemPosition,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// Allows moving items from any position to any other position items can
    /// be at. You should make sure, that the move makes sense (do not move
    /// items from shop to shop)
    ItemMove {
        /// The place of thing you move the item from
        from: ItemPosition,
        /// The position of the item you want to move to
        to: ItemPosition,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// Allows using a potion from any position
    UsePotion {
        /// The place of the potion you use from
        from: ItemPosition,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// Opens the message with the specified message id
    MessageOpen {
        /// The id of the message to view
        msg_id: i32,
    },
    /// Deletes a single message by its message id.
    MessageDelete {
        /// The id of the message to delete.
        msg_id: i32,
    },
    /// Fetched the full message contents for this news entry. The message
    /// contents will be parsed into `open_msg` in `Mail`.
    PlayerNewsView {
        /// The id of the news entry, that you are trying to view
        news_id: i64,
    },
    /// Pulls up your scrapbook to reveal more info, than normal
    ViewScrapbook,
    /// Views a specific pet. This fetches its stats and places it into the
    /// specified pet in the habitat
    ViewPet {
        /// The id of the pet, that you want to view
        pet_id: u16,
    },
    /// Unlocks a feature. The these unlockables can be found in
    /// `pending_unlocks` on `GameState`
    UnlockFeature {
        /// The thing to unlock
        unlockable: Unlockable,
    },
    /// Starts a fight against the enemy in the players portal
    FightPortal,
    /// Updates the current state of the dungeons. This is equivalent to
    /// clicking the Dungeon-Button in the game. It is strongly recommended to
    /// call this before fighting, since `next_free_fight` and the dungeon
    /// floors may not be updated otherwise. Notably, `FightDungeon` and
    /// `Update` do NOT update these values, so you can end up in an endless
    /// loop, if you are just relying on `next_free_fight` without calling
    /// `UpdateDungeons`
    UpdateDungeons,
    /// Enters a specific dungeon. This works for all dungeons, except the
    /// Tower, which you must enter via the `FightTower` command
    FightDungeon {
        /// The dungeon you want to fight in (except the tower). If you only
        /// have a `LightDungeon`, or `ShadowDungeon`, you need to call
        /// `into()` to turn them into a generic dungeon
        dungeon: Dungeon,
        /// If this is true, you will spend a mushroom, if the timer has not
        /// run out. Note, that this is currently ignored by the server for
        /// some reason
        use_mushroom: bool,
    },
    /// Enters the World Boss event screen
    WorldBossEnter,
    /// Update minor things in the world boss event, such as the attack timers
    WorldBossUpdate,
    /// Changes the target of the current world boss fight.
    WorldBossChangeTarget {
        /// The segment to target
        target: WorldBossTowerSegment,
    },
    /// Buys a new catapult for the fight against the world boss
    WorldBossBuyCatapult {
        // You can buy catapult with a duration between [1, 10] hours
        /// Duration of the catapult in hours (up to 10 hours)
        length: u32,
    },
    /// Buys a catapult upgrade for the world boss fight.
    WorldBossBuyUpgrade {
        /// The index of the offer in
        /// [`WorldBossEvent::upgrade_offers`]
        offer_idx: usize,
        /// Whether to pay with mushrooms instead of catalysts and resources
        use_mushrooms: bool,
    },
    /// Destroys the catapult currently owned by the player
    WorldBossRemoveCatapult,
    /// Collects all chests in `available_daily_chests`
    WorldBossCollectDailyChests,
    /// Collects battle rewards from
    /// [`WorldBossEvent::battle_reward_chests`]
    WorldBossCollectBattleRewards,
    /// Buys projectiles for the world boss catapult.
    WorldBossProjectileBuy {
        /// The index of the offer in
        /// [`WorldBossEvent::upgrade_offers`]
        offer_idx: usize,
        /// The quantity package to buy
        amount: ProjectileOfferQuantity,
    },
    /// Attacks the requested level of the tower
    FightTower {
        /// The current level you are on the tower
        current_level: u8,
        /// If this is true, you will spend a mushroom, if the timer has not
        /// run out. Note, that this is currently ignored by the server for
        /// some reason
        use_mush: bool,
    },
    /// Fights the player opponent with your pet
    FightPetOpponent {
        /// The habitat opponent you want to attack the opponent in
        habitat: HabitatType,
        /// The id of the player you want to fight
        opponent_id: PlayerId,
    },
    /// Fights the pet in the specified habitat dungeon
    FightPetDungeon {
        /// If this is true, you will spend a mushroom, if the timer has not
        /// run out. Note, that this is currently ignored by the server for
        /// some reason
        use_mush: bool,
        /// The habitat, that you want to fight in
        habitat: HabitatType,
        /// This is `explored + 1` of the given habitat. Note that 20 explored
        /// is the max, so providing 21 here will return an err
        enemy_pos: u32,
        /// This `pet_id` is the id of the pet you want to send into battle.
        /// The pet has to be from the same habitat, as the dungeon you are
        /// trying
        player_pet_id: u32,
    },
    /// Brews a potion at the witch. This will consume 10 fruit from the given
    /// habitat
    BrewPotion {
        /// The habitat fruit type to consume
        fruit_type: HabitatType,
    },
    /// Sets the guild info. Note the info about length limit from
    /// `SetDescription` for the description
    GuildSetInfo {
        /// The description you want to set
        description: String,
        /// The emblem you want to set
        emblem: Emblem,
    },
    /// Gambles the desired amount of silver. Picking the right thing is not
    /// actually required. That just masks the determined result. The result
    /// will be in `gamble_result` on `Tavern`
    GambleSilver {
        /// The amount of silver to gamble
        amount: u64,
    },
    /// Gambles the desired amount of mushrooms. Picking the right thing is not
    /// actually required. That just masks the determined result. The result
    /// will be in `gamble_result` on `Tavern`
    GambleMushrooms {
        /// The amount of mushrooms to gamble
        amount: u64,
    },
    /// Sends a message to another player
    SendMessage {
        /// The name of the player to send a message to
        to: String,
        /// The message to send
        msg: String,
    },
    /// The description may only be 240 chars long, when it reaches the
    /// server. The problem is, that special chars like '/' have to get
    /// escaped into two chars "$s" before getting sent to the server.
    /// That means this string can be 120-240 chars long depending on the
    /// amount of escaped chars. We 'could' truncate the response, but
    /// that could get weird with character boundaries in UTF8 and split the
    /// escapes themselves, so just make sure you provide a valid value here
    /// to begin with and be prepared for a server error
    SetDescription {
        /// The description to set
        description: String,
    },
    /// Drops the item from the specified position into the witches cauldron
    WitchDropCauldron {
        /// The position of the item, that you want to drop into the cauldron.
        /// See [`PlayerItemPosition`] for how to obtain it
        item_pos: PlayerItemPosition,
    },
    /// Uses the blacksmith with the specified action on the specified item
    Blacksmith {
        /// The position of the item, that you want to use at the blacksmith.
        /// See [`PlayerItemPosition`] for how to obtain it
        item_pos: PlayerItemPosition,
        /// The action you want to use on the item
        action: BlacksmithAction,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// Upgrades the item at the specified position the given amount of times
    BlacksmithUpgradeItem {
        /// The position of the item, that you want to use at the blacksmith.
        /// See [`PlayerItemPosition`] for how to obtain it
        item_pos: PlayerItemPosition,
        /// The number of times to upgrade the item
        amount: u32,
    },
    /// Sends the specified message in the guild chat
    GuildSendChat {
        /// The message to send
        message: String,
    },
    /// Enchants the currently worn item, associated with this enchantment,
    /// with the enchantment
    WitchEnchant {
        /// The enchantment to apply
        enchantment: EnchantmentIdent,
    },
    /// Enchants the item the companion has equipped, which is associated with
    /// this enchantment.
    WitchEnchantCompanion {
        /// The enchantment to apply
        enchantment: EnchantmentIdent,
        /// The companion you want to enchant the item of
        companion: CompanionClass,
    },
    /// The recommended underworld enemy is dynamically fetched by the game
    /// by querying the Hall of Fame with a special command. As such, the
    /// result of this command will be parsed as a normal Hall of Fame lookup
    /// in the `GameState`
    UpdateLureSuggestion,
    /// Looks up who the suggested player for the underworld actually is. The
    /// result will be in `hall_of_fames.players`, since this command basically
    /// just queries the Hall of Fame
    ViewLureSuggestion {
        /// The suggested enemy fetched using `UpdateLureSuggestion`
        suggestion: LureSuggestion,
    },
    /// Enters the wheel screen. This refreshes the wheel state in
    /// `game_state.specials.wheel` and, if `request_config` is set, also
    /// fetches the static configuration of every wheel
    WheelOfFortuneEnter {
        /// Whether the server should include the wheel configuration in the
        /// response
        request_config: bool,
    },
    /// Spins one of the wheels. All information about when you can spin, or
    /// what you won are in `game_state.specials.wheel`
    WheelOfFortuneSpin {
        /// The wheel you want to spin
        wheel: WheelType,
        /// The resource you want to spend to spin the wheel. Note, that not
        /// every wheel accepts every payment
        turn: WheelTurnType,
    },
    /// Collects the reward for event points
    CollectEventTaskReward {
        /// One of \[0,1,2], depending on which reward has been unlocked
        pos: usize,
    },
    /// Collects the reward for collecting points.
    CollectDailyQuestReward {
        /// One of \[0,1,2], depending on which chest you want to collect
        pos: usize,
    },
    /// Moves an item from any player owned position into an equipment slot of
    /// the player. This can be used to equip items, but also to socket/replace
    /// gems
    Equip {
        /// The position, that you want to equip in the equipment slot.
        /// See [`PlayerItemPosition`] for how to obtain it
        from_pos: PlayerItemPosition,
        /// The slot of the item you want to equip
        to_slot: EquipmentSlot,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// Moves an item from any player owned position into an equipment slot of
    /// the given companion
    EquipCompanion {
        /// The position, that you want to equip in the companion equipment
        /// slot. See [`PlayerItemPosition`] for how to obtain it
        from_pos: PlayerItemPosition,
        /// The slot of the companion you want to equip
        to_slot: EquipmentSlot,
        /// The companion you want to equip
        to_companion: CompanionClass,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// Collects a specific resource from the fortress
    FortressGather {
        /// The type of resource you want to collect
        resource: FortressResourceType,
    },
    /// Changes the fortress enemy to the counterattackable enemy
    FortressChangeEnemy {
        /// The id of the counter attack notification mail of the enemy, that
        /// you want to change to
        msg_id: i64,
    },
    /// Collects resources from the fortress secret storage
    /// Note that the official client only ever collects either stone or wood
    /// but not both at the same time
    FortressGatherSecretStorage {
        /// The amount of stone you want to collect
        stone: u64,
        /// The amount of wood you want to collect
        wood: u64,
    },
    /// Builds, or upgrades a building in the fortress
    FortressBuild {
        /// The building you want to upgrade, or build
        f_type: FortressBuildingType,
    },
    /// Cancels the current build/upgrade, of the specified building in the
    /// fortress
    FortressBuildCancel {
        /// The building you want to cancel the upgrade, or build of
        f_type: FortressBuildingType,
    },
    /// Finish building/upgrading a Building
    /// When mushrooms != 0, mushrooms will be used to "skip" the upgrade
    /// timer. However, this command also needs to be sent when not
    /// skipping the wait, with mushrooms = 0, after the build/upgrade
    /// timer has finished.
    FortressBuildFinish {
        /// The building you want to upgrade, or build
        f_type: FortressBuildingType,
        /// The amount of mushrooms to use to skip the build timer (0 if the
        /// timer has expired)
        mushrooms: u32,
    },
    /// Builds new units of the selected type
    FortressBuildUnit {
        /// The type of unit to build
        unit: FortressUnitType,
        /// The number of units to build
        count: u32,
    },
    /// Starts the search for gems
    FortressGemStoneSearch,
    /// Cancels the search for gems
    FortressGemStoneSearchCancel,
    /// Finishes the gem stone search using the appropriate amount of
    /// mushrooms. The price is one mushroom per 600 sec / 10 minutes of time
    /// remaining
    FortressGemStoneSearchFinish {
        /// The amount of mushrooms to use to skip the build timer (0 if the
        /// timer has expired)
        mushrooms: u32,
    },
    /// Attacks the current fortress attack target with the provided amount of
    /// soldiers
    FortressAttack {
        /// The number of soldiers to send into the attack
        soldiers: u32,
    },
    /// Re-rolls the enemy in the fortress
    FortressNewEnemy {
        /// If the arena timer has not elapsed yet, this will spend a mushroom
        /// and fight regardless. Currently the server ignores this and fights
        /// always, but the client sends the correctly set command, so you
        /// should too
        use_mushroom: bool,
    },
    /// Sets the fortress enemy to the counterattack target of the message
    FortressSetCAEnemy {
        /// The id of the message to view
        msg_id: u32,
    },
    /// Views the replay of a combat log entry
    ReplayFight {
        /// The id of the message
        msg_id: u32,
    },
    /// Upgrades the Hall of Knights to the next level
    FortressUpgradeHallOfKnights,
    /// Upgrades the given unit in the fortress using the smith
    FortressUpgradeUnit {
        /// The unit you want to upgrade
        unit: FortressUnitType,
    },
    /// Sends a whisper message to another player
    Whisper {
        /// The name of the player to send the private message to
        player_name: String,
        /// The message to send
        message: String,
    },
    /// Collects the resources of the selected type in the underworld
    UnderworldCollect {
        /// The type of resource you want to collect
        resource: UnderworldResourceType,
    },
    /// Upgrades the selected underworld unit by one level
    UnderworldUnitUpgrade {
        /// The type of unit to build
        unit: UnderworldUnitType,
    },
    /// Starts the upgrade of a building in the underworld
    UnderworldUpgradeStart {
        /// The underworld building to upgrade
        building: UnderworldBuildingType,
        /// The amount of mushrooms to use to skip the build timer (0 if the
        /// timer has expired)
        mushrooms: u32,
    },
    /// Cancels the upgrade of a building in the underworld
    UnderworldUpgradeCancel {
        /// The underworld building to upgrade
        building: UnderworldUnitType,
    },
    /// Finishes an upgrade after the time has run out (or before using
    /// mushrooms)
    UnderworldUpgradeFinish {
        /// The underworld building to upgrade
        building: UnderworldBuildingType,
        /// The amount of mushrooms to use to skip the build timer (0 if the
        /// timer has expired)
        mushrooms: u32,
    },
    /// Lures a player into the underworld
    UnderworldAttack {
        /// The ID of the player to attack in the underworld
        player_id: PlayerId,
    },
    /// Rolls the dice. The first round should be all re-rolls, after that,
    /// either re-roll again, or take some of the dice on the table
    RollDice {
        /// The resource you want to spend to spin the wheel
        payment: RollDicePrice,
        /// The state/selection for each of the 5 dice
        dices: [DiceType; 5],
    },
    /// Feeds one of your pets
    PetFeed {
        /// The id of the pet to feed
        pet_id: u32,
        /// The total amount of fruit you have accross all habitats.
        /// The server uses this kind of like a checksum to make sure the users
        /// request is not desynced, i.e. the user presses, has bad network,
        /// nothing happens, presses again to try again and it suddenly feeds
        /// the pet twice after both requests have reached the server.
        total_fruit_count: u32,
    },
    /// Fights with the guild pet against the hydra
    GuildPetBattle {
        /// If the arena timer has not elapsed yet, this will spend a mushroom
        /// and fight regardless. Currently the server ignores this and fights
        /// always, but the client sends the correctly set command, so you
        /// should too
        use_mushroom: bool,
    },
    /// Upgrades an idle building by the requested amount
    IdleUpgrade {
        /// The idle game building to upgrade
        typ: IdleBuildingType,
        /// The quantity package to buy
        amount: IdleUpgradeAmount,
    },
    /// Sacrifice all the money in the idle game for runes
    IdleSacrifice,
    /// Upgrades a skill to the requested attribute. Should probably be just
    /// current + 1 to mimic a user clicking
    UpgradeSkill {
        /// The attribute you want to increase
        attribute: AttributeType,
        /// The expected attribute value after upgrading
        next_attribute: u32,
    },
    /// Spend 1 mushroom to update the inventory of a shop
    RefreshShop {
        /// The shop whose inventory to refresh
        shop: ShopType,
    },
    /// Fetches the Hall of Fame page for guilds
    HallOfFameGroupPage {
        /// The page of the Hall of Fame you want to query.
        ///
        /// 0 => rank(0..=50), 1 => rank(51..=101), ...
        page: u32,
    },
    /// Crawls the Hall of Fame page for the underworld
    HallOfFameUnderworldPage {
        /// The page of the Hall of Fame you want to query.
        ///
        /// 0 => rank(0..=50), 1 => rank(51..=101), ...
        page: u32,
    },
    /// Requests a page of the pet Hall of Fame.
    HallOfFamePetsPage {
        /// The page of the Hall of Fame you want to query.
        ///
        /// 0 => rank(0..=50), 1 => rank(51..=101), ...
        page: u32,
    },
    /// Switch equipment with the mannequin, if it is unlocked
    SwapMannequin,
    /// Updates your flag in the Hall of Fame
    UpdateFlag {
        /// The country flag to display in the Hall of Fame, or `None` to clear
        /// it
        flag: Option<Flag>,
    },
    /// Changes if you can receive invites or not
    BlockGuildInvites {
        /// Whether to block incoming guild invitations
        block_invites: bool,
    },
    /// Changes if you want to get tips in the gui. Does nothing for the API
    ShowTips {
        /// Whether to show tips in the GUI
        show_tips: bool,
    },
    /// Change your password. Note that I have not tested this and this might
    /// invalidate your session
    ChangePassword {
        /// The username of the player you are trying to login
        username: String,
        /// The current password
        old: String,
        /// The new password to set
        new: String,
    },
    /// Changes your mail to another address
    ChangeMailAddress {
        /// The current registered email address
        old_mail: String,
        /// The new email address to set
        new_mail: String,
        /// The password of the new account
        password: String,
        /// The username of the player you are trying to login
        username: String,
    },
    /// Sets the language of the character. This should be basically
    /// irrelevant, but is still included for completeness sake. Expects a
    /// valid country code. I have not tested all, but it should be one of:
    /// `ru,fi,ar,tr,nl,ja,it,sk,fr,ko,pl,cs,el,da,en,hr,de,zh,sv,hu,pt,es,
    /// pt-br, ro`
    #[deprecated = "Use the 'SetClientLanguage' enum instead"]
    SetLanguage {
        /// The country code string of the language to set
        language: String,
    },
    /// Sets the relation to another player
    SetPlayerRelation {
        /// The ID of the player to attack in the underworld
        player_id: PlayerId,
        /// The relationship status to assign
        relation: Relationship,
    },
    /// I have no character with anything but the default (0) to test this
    /// with. If I had to guess, they continue sequentially
    SetPortraitFrame {
        /// The ID of the portrait frame to equip
        portrait_id: i64,
    },
    /// Swaps the runes of two items
    SwapRunes {
        /// The position that you want to move the item from.
        /// See [`PlayerItemPosition`] for how to obtain it
        from: ItemPlace,
        /// The position, that you want to equip in the equipment slot.
        /// See [`PlayerItemPosition`] for how to obtain it
        from_pos: usize,
        /// The position that you want to move the item to.
        /// See [`PlayerItemPosition`] for how to obtain it
        to: ItemPlace,
        /// The index position of the destination item
        to_pos: usize,
    },
    /// Changes the look of the item to the selected `raw_model_id` for 10
    /// mushrooms. Note that this is NOT the normal model id. it is the
    /// `model_id + (class as usize) * 1000` if I remember correctly. Pretty
    /// sure nobody will ever use this though, as it is only for looks.
    ChangeItemLook {
        /// The location of the item
        inv: ItemPlace,
        /// The position of the potion you want to remove
        pos: usize,
        /// The raw appearance / model ID to apply to the item
        raw_model_id: u16,
    },
    /// Continues the expedition by picking one of the <=3 encounters \[0,1,2\]
    ExpeditionPickEncounter {
        /// The position of the encounter you want to pick
        pos: usize,
    },
    /// Continues the expedition, if you are currently in a situation, where
    /// there is only one option. This can be starting a fighting, or starting
    /// the wait after a fight (collecting the non item reward). Behind the
    /// scenes this is just ExpeditionPickReward(0)
    ExpeditionContinue,
    /// If there are multiple items to choose from after fighting a boss, you
    /// can choose which one to take here. \[0,1,2\]
    ExpeditionPickReward {
        /// The array position/index of the reward you want to take
        pos: usize,
    },
    /// Starts one of the two expeditions \[0,1\]
    ExpeditionStart {
        /// The index of the expedition to start
        pos: usize,
    },
    /// Starts the normal (not the ultimate) legendary dungeon
    LegendaryDungeonEnter {
        /// The theme of the legendary dungeon to enter
        theme: LegendaryDungeonEventTheme,
    },
    /// Buy a curse in the `KeyToFailureShop`
    LegendaryDungeonBuyCurse {
        /// The curse effect to purchase
        effect: DungeonEffectType,
        /// The number of keys to spend
        keys: u32,
    },
    /// Buy a blessing in the `KeyMasterShop`
    LegendaryDungeonBuyBlessing {
        /// The curse effect to purchase
        effect: DungeonEffectType,
        /// The number of keys to spend
        keys: u32,
    },
    /// Interacts with the encounter. This is the default, just entered the
    /// room and click on the thing, action for anything, that is not a fight
    LegendaryDungeonEncounterInteract,
    /// Escapes from an encounter, that is willing to fight and may attack you
    /// for escaping
    LegendaryDungeonEncounterEscape,
    /// Leaves the encounter room without interacting with ever having
    /// interacted with the encounter
    LegendaryDungeonEncounterLeave,
    /// Requests new goods from the merchant in the legendary dungeon
    LegendaryDungeonMerchantNewGoods,
    /// Leaves non-encounter rooms
    LegendaryDungeonRoomLeave,
    /// Play Rock, Paper, Scissors with your provided choice. I don't think
    /// this makes a difference, but you still have the option to choose one
    LegendaryDungeonPlayRPC {
        /// The RPS choice (Rock, Paper, or Scissors)
        choice: RPSChoice,
    },
    /// Takes an item from the legendary dungeon and moves it to the specified
    /// player owned position
    LegendaryDungeonTakeItem {
        /// The idx of the item in the dungeon, that you want to take, if there
        /// are multiple. Should just be 0 in most cases
        item_idx: usize,
        /// The inventory you move the item to.
        /// See [`PlayerItemPosition`] for how to obtain it
        inventory_to: PlayerItemPosition,
        /// Identifies the source item to ensure it has not changed since
        /// you looked at it (shop reroll, etc.). You can get this ident by
        /// calling `.command_ident()` on any Item
        item_ident: ItemCommandIdent,
    },
    /// You are in a (golden) room, that has some sort of gimmick. This could
    /// be the locker room, or smth. else. In those cases you can either
    /// interact, or leave
    LegendaryDungeonRoomInteract,
    /// The dungeon is in a state, that there is only one option, which the
    /// official client will automatically do. This mainly happens, when you
    /// Have interacted with the room and the game "automatically" continues,
    /// because otherwise you would just awkwardly stand in the same room until
    /// you "flee"
    LegendaryDungeonForcedContinue,
    /// You have defeated the monster. Collect the key, that it dropped to
    /// continue
    LegendaryDungeonMonsterCollectKey,
    /// Picks either the left, or the right door
    LegendaryDungeonPickDoor {
        /// 0 => left, 1 => right
        pos: usize,
        /// The type of the door, that you want to enter
        typ: DoorType,
    },
    /// Picks a Gem of Fate reward in the legendary dungeon.
    LegendaryDungeonPickGem {
        /// The type of Gem of Fate to select
        gem_type: GemOfFateType,
    },
    /// Interacts with the current legendary dungeon room.
    LegendaryDungeonInteract {
        /// The raw action ID to send
        val: usize,
    },
    /// Skips the waiting period of the current expedition. Note that mushroom
    /// may not always be possible
    ExpeditionSkipWait {
        /// The "currency" you want to skip the expedition
        typ: TimeSkip,
    },
    /// This sets the "Questing instead of expeditions" value in the settings.
    /// This will decide if you can go on expeditions, or do quests, when
    /// expeditions are available. Going on the "wrong" one will return an
    /// error. Similarly this setting can only be changed, when no Thirst for
    /// Adventure has been used today, so make sure to check if that is full
    /// and `beer_drunk == 0`
    SetQuestsInsteadOfExpeditions {
        /// The value you want to set
        value: ExpeditionSetting,
    },
    /// Changes the language of the client
    SetClientLanguage {
        /// The country code string of the language to set
        language: Language,
    },
    /// Enters or joins the Hellevator event
    HellevatorEnter,
    /// Views the guild ranking within the Hellevator event
    HellevatorViewGuildRanking,
    /// Fights the current Hellevator monster.
    HellevatorFight {
        /// If the arena timer has not elapsed yet, this will spend a mushroom
        /// and fight regardless. Currently the server ignores this and fights
        /// always, but the client sends the correctly set command, so you
        /// should too
        use_mushroom: bool,
    },
    /// Buys an item from the Hellevator shop.
    HellevatorBuy {
        /// The slot/position of the item in the Hellevator shop
        position: usize,
        /// The idle game building to upgrade
        typ: HellevatorTreatType,
        /// The price of the treat
        price: u32,
        /// If the arena timer has not elapsed yet, this will spend a mushroom
        /// and fight regardless. Currently the server ignores this and fights
        /// always, but the client sends the correctly set command, so you
        /// should too
        use_mushroom: bool,
    },
    /// Refreshes / rerolls the goods in the Hellevator merchant shop
    HellevatorRefreshShop,
    /// Joins the guild raid against the Hellevator boss.
    HellevatorJoinHellAttack {
        /// If the arena timer has not elapsed yet, this will spend a mushroom
        /// and fight regardless. Currently the server ignores this and fights
        /// always, but the client sends the correctly set command, so you
        /// should too
        use_mushroom: bool,
        /// The plain/target index for the attack
        plain: usize,
    },
    /// Claims today's daily reward in the Hellevator event
    HellevatorClaimDaily,
    /// Claims yesterday's daily reward in the Hellevator event
    HellevatorClaimDailyYesterday,
    /// Claims the final reward after the Hellevator event concludes
    HellevatorClaimFinal,
    /// Previews the upcoming rewards for the Hellevator event
    HellevatorPreviewRewards,
    /// Requests a page of the Hellevator Hall of Fame.
    HallOfFameHellevatorPage {
        /// The page of the Hall of Fame you want to query.
        ///
        /// 0 => rank(0..=50), 1 => rank(51..=101), ...
        page: usize,
    },
    /// Requests a preview of the claimable deliveries.
    ClaimablePreview {
        /// The id of the message to view
        msg_id: i64,
    },
    /// Claims a delivery from the claimable mail.
    ClaimableClaim {
        /// The id of the message to view
        msg_id: i64,
    },
    /// Spend 1000 mushrooms to buy a gold frame
    BuyGoldFrame,
    /// Initiates combat with the monster in the current legendary dungeon room
    LegendaryDungeonMonsterFight,
    /// Flees or escapes from the monster in the current legendary dungeon room
    LegendaryDungeonMonsterEscape,
}

/// This is the "Questing instead of expeditions" value in the settings
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ExpeditionSetting {
    /// When expeditions are available, this setting will enable expeditions to
    /// be started. This will disable questing, until either this setting is
    /// disabled, or expeditions have ended. Trying to start a quest with this
    /// setting set will return an error
    PreferExpeditions,
    /// When expeditions are available, they will be ignored, until either this
    /// setting is disabled, or expeditions have ended. Starting an
    /// expedition with this setting set will error
    #[default]
    PreferQuests,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Actions that can be performed at the blacksmith
pub enum BlacksmithAction {
    /// Dismantle an item into resources (metal and arcane splinters)
    Dismantle = 201,
    /// Add or upgrade a socket on an item using resources
    SocketUpgrade = 202,
    /// Add or upgrade a socket on an item using mushrooms
    SocketUpgradeWithMushrooms = 212,
    /// Extract an embedded gem from an item using resources
    GemExtract = 203,
    /// Extract an embedded gem from an item using mushrooms
    GemExtractWithMushrooms = 213,
}

/// The price you have to pay to roll the dice
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RollDicePrice {
    /// Free roll
    Free = 0,
    /// Pay using mushrooms
    Mushrooms,
    /// Pay using an hourglass
    Hourglass,
}

/// The type of dice you want to play with.
#[derive(Debug, Clone, Copy, FromPrimitive, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum DiceType {
    /// This means you want to discard whatever dice was previously at this
    /// position. This is also the type you want to fill the array with, if you
    /// start a game
    ReRoll,
    Silver,
    Stone,
    Wood,
    Souls,
    Arcane,
    Hourglass,
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The reward won from the tavern dice minigame
pub struct DiceReward {
    /// The resource you have won
    pub win_typ: DiceType,
    /// The amounts of the resource you have won
    pub amount: u32,
}

/// A type of attribute
#[derive(
    Debug, Copy, Clone, PartialEq, Eq, Enum, FromPrimitive, Hash, EnumIter,
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum AttributeType {
    Strength = 1,
    Dexterity = 2,
    Intelligence = 3,
    Constitution = 4,
    Luck = 5,
}

/// A type of shop. This is a subset of `ItemPlace`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, EnumIter, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum ShopType {
    #[default]
    Weapon = 3,
    Magic = 4,
}

/// The "currency" you want to use to skip a quest
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum TimeSkip {
    Mushroom = 1,
    Glass = 2,
    Free = 4,
}

/// The allowed amounts, that you can upgrade idle buildings by
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum IdleUpgradeAmount {
    /// Upgrades as much as we can afford to
    Max = -1,
    /// Upgrades one building
    One = 1,
    /// Upgrades the building ten times
    Ten = 10,
    /// Upgrades the building twenty-five times
    TwentyFive = 25,
    /// Upgrades the building one hundred times
    Hundred = 100,
}

impl Command {
    /// Returns the unencrypted string, that has to be sent to the server to
    /// perform the request
    #[allow(deprecated, clippy::useless_format)]
    #[cfg(feature = "session")]
    pub(crate) fn request_string(
        &self,
    ) -> Result<String, crate::error::SFError> {
        const APP_VERSION: &str = "308010000000";
        use crate::{
            error::SFError,
            gamestate::dungeons::{LightDungeon, ShadowDungeon},
            misc::{HASH_CONST, sha1_hash, to_sf_string},
        };

        Ok(match self {
            Command::Custom {
                cmd_name,
                arguments: values,
            } => {
                format!("{cmd_name}:{}", values.join("/"))
            }
            Command::Login {
                username,
                pw_hash,
                login_count,
            } => {
                let full_hash = sha1_hash(&format!("{pw_hash}{login_count}"));
                format!(
                    "AccountLogin:{username}/{full_hash}/{login_count}/\
                     unity3d_webglplayer//{APP_VERSION}///0/"
                )
            }
            #[cfg(feature = "sso")]
            Command::SSOLogin {
                uuid, character_id, ..
            } => format!(
                "SFAccountCharLogin:{uuid}/{character_id}/unity3d_webglplayer/\
                 /{APP_VERSION}"
            ),
            Command::Register {
                username,
                password,
                gender,
                race,
                class,
            } => {
                // TODO: Custom portrait
                format!(
                    "AccountCreate:{username}/{password}/{username}@playa.sso/\
                     {}/{}/{}/8,203,201,6,199,3,1,2,1/0//en",
                    *gender as usize + 1,
                    *race as usize,
                    *class as usize + 1
                )
            }
            Command::Update => "Poll:".to_string(),
            Command::HallOfFamePage { page } => {
                let per_page = 51;
                let pos = 26 + (per_page * page);
                format!("PlayerGetHallOfFame:{pos}//25/25")
            }
            Command::HallOfFameFortressPage { page } => {
                let per_page = 51;
                let pos = 26 + (per_page * page);
                format!("FortressGetHallOfFame:{pos}//25/25")
            }
            Command::HallOfFameGroupPage { page } => {
                let per_page = 51;
                let pos = 26 + (per_page * page);
                format!("GroupGetHallOfFame:{pos}//25/25")
            }
            Command::HallOfFameUnderworldPage { page } => {
                let per_page = 51;
                let pos = 26 + (per_page * page);
                format!("UnderworldGetHallOfFame:{pos}//25/25")
            }
            Command::HallOfFamePetsPage { page } => {
                let per_page = 51;
                let pos = 26 + (per_page * page);
                format!("PetsGetHallOfFame:{pos}//25/25")
            }
            Command::ViewPlayer { ident } => format!("PlayerLookAt:{ident}"),
            Command::BuyBeer => format!("PlayerBeerBuy:"),
            Command::StartQuest {
                quest_pos,
                overwrite_inv,
            } => {
                format!(
                    "PlayerAdventureStart:{}/{}",
                    quest_pos + 1,
                    u8::from(*overwrite_inv)
                )
            }
            Command::CancelQuest => format!("PlayerAdventureStop:"),
            Command::FinishQuest { skip } => {
                format!(
                    "PlayerAdventureFinished:{}",
                    skip.map_or(0, |a| a as u8)
                )
            }
            Command::StartWork { hours } => format!("PlayerWorkStart:{hours}"),
            Command::CancelWork => format!("PlayerWorkStop:"),
            Command::FinishWork => format!("PlayerWorkFinished:"),
            Command::CheckNameAvailable { name } => {
                format!("AccountCheck:{name}")
            }
            Command::BuyMount { mount } => {
                format!("PlayerMountBuy:{}", *mount as usize)
            }
            Command::IncreaseAttribute {
                attribute,
                increase_to,
            } => format!(
                "PlayerAttributIncrease:{}/{increase_to}",
                *attribute as u8
            ),
            Command::RemovePotion { pos } => {
                format!("PlayerPotionKill:{}", pos + 1)
            }
            Command::CheckArena => format!("PlayerArenaEnemy:"),
            Command::Fight { name, use_mushroom } => {
                format!("PlayerArenaFight:{name}/{}", u8::from(*use_mushroom))
            }
            Command::CollectCalendar => format!("PlayerOpenCalender:"),
            Command::UpgradeSkill {
                attribute,
                next_attribute,
            } => format!(
                "PlayerAttributIncrease:{}/{next_attribute}",
                *attribute as i64
            ),
            Command::RefreshShop { shop } => {
                format!("PlayerNewWares:{}", *shop as usize - 2)
            }
            Command::ViewGuild { guild_ident } => {
                format!("GroupLookAt:{guild_ident}")
            }
            Command::GuildFound { name } => format!("GroupFound:{name}"),
            Command::GuildInvitePlayer { name } => {
                format!("GroupInviteMember:{name}")
            }
            Command::GuildKickPlayer { name } => {
                format!("GroupRemoveMember:{name}")
            }
            Command::GuildSetLeader { name } => {
                format!("GroupSetLeader:{name}")
            }
            Command::GuildToggleOfficer { name } => {
                format!("GroupSetOfficer:{name}")
            }
            Command::GuildLoadMushrooms => {
                format!("GroupIncreaseBuilding:0")
            }
            Command::GuildIncreaseSkill { skill, current } => {
                format!("GroupSkillIncrease:{}/{current}", *skill as usize)
            }
            Command::GuildJoinAttack => format!("GroupReadyAttack:"),
            Command::GuildJoinDefense => format!("GroupReadyDefense:"),
            Command::GuildAttack { guild } => {
                format!("GroupAttackDeclare:{guild}")
            }
            Command::GuildRaid => format!("GroupRaidDeclare:"),
            Command::ToiletFlush => format!("PlayerToilettFlush:"),
            Command::ToiletOpen => format!("PlayerToilettOpenWithKey:"),
            Command::FightTower {
                current_level: progress,
                use_mush,
            } => {
                format!("PlayerTowerBattle:{progress}/{}", u8::from(*use_mush))
            }
            Command::ToiletDrop { item_pos } => {
                format!("PlayerToilettLoad:{item_pos}")
            }
            Command::GuildPortalBattle => format!("GroupPortalBattle:"),
            Command::GuildGetFightableTargets => {
                format!("GroupFightableTargets:")
            }
            Command::FightPortal => format!("PlayerPortalBattle:"),
            Command::MessageOpen { msg_id } => {
                format!("PlayerMessageView:{msg_id}")
            }
            Command::MessageDelete { msg_id } => {
                format!("PlayerMessageDelete:{msg_id}")
            }
            Command::ViewScrapbook => format!("PlayerPollScrapbook:"),
            Command::ViewPet { pet_id: pet_index } => {
                format!("PetsGetStats:{pet_index}")
            }
            Command::BuyShop {
                shop_pos,
                new_pos,
                item_ident,
            } => format!("PlayerItemMove:{shop_pos}/{new_pos}/{item_ident}"),
            Command::SellShop {
                item_pos,
                item_ident,
            } => {
                let mut rng = fastrand::Rng::new();
                let shop = if rng.bool() {
                    ShopType::Magic
                } else {
                    ShopType::Weapon
                };
                let shop_pos = rng.u32(0..6);
                format!(
                    "PlayerItemMove:{item_pos}/{}/{}/{item_ident}",
                    shop as usize,
                    shop_pos + 1,
                )
            }
            Command::PlayerItemMove {
                from,
                to,
                item_ident,
            } => format!("PlayerItemMove:{from}/{to}/{item_ident}"),
            Command::ItemMove {
                from,
                to,
                item_ident,
            } => format!("PlayerItemMove:{from}/{to}/{item_ident}"),
            Command::UsePotion { from, item_ident } => {
                format!("PlayerItemMove:{from}/1/0/{item_ident}")
            }
            Command::UnlockFeature { unlockable } => format!(
                "UnlockFeature:{}/{}",
                unlockable.main_ident, unlockable.sub_ident
            ),
            Command::GuildSetInfo {
                description,
                emblem,
            } => format!(
                "GroupSetDescription:{}§{}",
                emblem.server_encode(),
                to_sf_string(description)
            ),
            Command::SetDescription { description } => {
                format!("PlayerSetDescription:{}", to_sf_string(description))
            }
            Command::GuildSendChat { message } => {
                format!("GroupChat:{}", to_sf_string(message))
            }
            Command::GambleSilver { amount } => {
                format!("PlayerGambleGold:{amount}")
            }
            Command::GambleMushrooms { amount } => {
                format!("PlayerGambleCoins:{amount}")
            }
            Command::SendMessage { to, msg } => {
                format!("PlayerMessageSend:{to}/{}", to_sf_string(msg))
            }
            Command::WitchDropCauldron { item_pos } => {
                format!("PlayerWitchSpendItem:{item_pos}")
            }
            Command::Blacksmith {
                item_pos,
                action,
                item_ident,
            } => format!(
                "PlayerItemMove:{item_pos}/{}/-1/{item_ident}",
                *action as usize
            ),
            Command::BlacksmithUpgradeItem { item_pos, amount } => {
                format!("PlayerItemUpgrade:{item_pos}/{amount}")
            }
            Command::WitchEnchant { enchantment } => {
                format!("PlayerWitchEnchantItem:{}/1", enchantment.0)
            }
            Command::WitchEnchantCompanion {
                enchantment,
                companion,
            } => {
                format!(
                    "PlayerWitchEnchantItem:{}/{}",
                    enchantment.0,
                    *companion as u8 + 101,
                )
            }
            Command::Equip {
                from_pos,
                to_slot,
                item_ident,
            } => {
                let to: PlayerItemPosition = (*to_slot).into();
                format!("PlayerItemMove:{from_pos}/{to}/{item_ident}")
            }
            Command::EquipCompanion {
                from_pos,
                to_slot,
                to_companion,
                item_ident,
            } => {
                let to = to_slot.to_companion_pos(*to_companion);
                format!("PlayerItemMove:{from_pos}/{to}/{item_ident}")
            }
            Command::UpdateLureSuggestion => {
                format!("PlayerGetHallOfFame:-4//0/0")
            }
            Command::WheelOfFortuneEnter { request_config } => {
                format!("WheelOfFortuneEnter:{}", u8::from(*request_config))
            }
            Command::WheelOfFortuneSpin { wheel, turn } => {
                format!("WheelOfFortuneSpin:{}/{}", *wheel as u8, *turn as u8)
            }
            Command::FortressGather { resource } => {
                format!("FortressGather:{}", *resource as usize + 1)
            }
            Command::FortressGatherSecretStorage { stone, wood } => {
                format!("FortressGatherTreasure:{wood}/{stone}")
            }
            Command::FortressBuild { f_type } => {
                format!("FortressBuildStart:{}/0", *f_type as usize + 1)
            }
            Command::FortressBuildCancel { f_type } => {
                format!("FortressBuildStop:{}", *f_type as usize + 1)
            }
            Command::FortressBuildFinish { f_type, mushrooms } => format!(
                "FortressBuildFinished:{}/{mushrooms}",
                *f_type as usize + 1
            ),
            Command::FortressBuildUnit { unit, count } => {
                format!("FortressBuildUnitStart:{}/{count}", *unit as usize + 1)
            }
            Command::FortressGemStoneSearch => {
                format!("FortressGemstoneStart:")
            }
            Command::FortressGemStoneSearchCancel => {
                format!("FortressGemStoneStop:")
            }
            Command::FortressGemStoneSearchFinish { mushrooms } => {
                format!("FortressGemstoneFinished:{mushrooms}")
            }
            Command::FortressAttack { soldiers } => {
                format!("FortressAttack:{soldiers}")
            }
            Command::FortressNewEnemy { use_mushroom: pay } => {
                format!("FortressEnemy:{}", usize::from(*pay))
            }
            Command::FortressSetCAEnemy { msg_id } => {
                format!("FortressEnemy:0/{msg_id}")
            }
            Command::ReplayFight { msg_id } => {
                format!("PlayerCombatLogView:{msg_id}")
            }
            Command::FortressUpgradeHallOfKnights => {
                format!("FortressGroupBonusUpgrade:")
            }
            Command::FortressUpgradeUnit { unit } => {
                format!("FortressUpgrade:{}", *unit as u8 + 1)
            }
            Command::Whisper {
                player_name: player,
                message,
            } => format!(
                "PlayerMessageWhisper:{}/{}",
                player,
                to_sf_string(message)
            ),
            Command::UnderworldCollect { resource } => {
                format!("UnderworldGather:{}", *resource as usize + 1)
            }
            Command::UnderworldUnitUpgrade { unit: unit_t } => {
                format!("UnderworldUpgradeUnit:{}", *unit_t as usize + 1)
            }
            Command::UnderworldUpgradeStart {
                building,
                mushrooms,
            } => format!(
                "UnderworldBuildStart:{}/{mushrooms}",
                *building as usize + 1
            ),
            Command::UnderworldUpgradeCancel { building } => {
                format!("UnderworldBuildStop:{}", *building as usize + 1)
            }
            Command::UnderworldUpgradeFinish {
                building,
                mushrooms,
            } => {
                format!(
                    "UnderworldBuildFinished:{}/{mushrooms}",
                    *building as usize + 1
                )
            }
            Command::UnderworldAttack { player_id } => {
                format!("UnderworldAttack:{player_id}")
            }
            Command::RollDice { payment, dices } => {
                let mut dices = dices.iter().fold(String::new(), |mut a, b| {
                    if !a.is_empty() {
                        a.push('/');
                    }
                    a.push((*b as u8 + b'0') as char);
                    a
                });

                if dices.is_empty() {
                    dices = "0/0/0/0/0".to_string();
                }
                format!("RollDice:{}/{}", *payment as usize, dices)
            }
            Command::PetFeed {
                pet_id,
                total_fruit_count,
            } => {
                format!("PlayerPetFeed:{pet_id}/{total_fruit_count}")
            }
            Command::GuildPetBattle { use_mushroom } => {
                format!("GroupPetBattle:{}", usize::from(*use_mushroom))
            }
            Command::IdleUpgrade { typ: kind, amount } => {
                format!("IdleIncrease:{}/{}", *kind as usize, *amount as i32)
            }
            Command::IdleSacrifice => format!("IdlePrestige:0"),
            Command::SwapMannequin => format!("PlayerDummySwap:301/1"),
            Command::UpdateFlag { flag } => {
                format!("PlayerSetFlag:{}", flag.map_or_default(Flag::code))
            }
            Command::BlockGuildInvites { block_invites } => {
                format!("PlayerSetNoGroupInvite:{}", u8::from(*block_invites))
            }
            Command::ShowTips { show_tips } => {
                #[allow(clippy::unreadable_literal)]
                {
                    format!(
                        "PlayerTutorialStatus:{}",
                        if *show_tips { 0 } else { 0xFFFFFFF }
                    )
                }
            }
            Command::ChangePassword { username, old, new } => {
                let old = sha1_hash(&format!("{old}{HASH_CONST}"));
                let new = sha1_hash(&format!("{new}{HASH_CONST}"));
                format!("AccountPasswordChange:{username}/{old}/106/{new}/")
            }
            Command::ChangeMailAddress {
                old_mail,
                new_mail,
                password,
                username,
            } => {
                let pass = sha1_hash(&format!("{password}{HASH_CONST}"));
                format!(
                    "AccountMailChange:{old_mail}/{new_mail}/{username}/\
                     {pass}/106"
                )
            }
            Command::SetLanguage { language } => {
                format!("AccountSetLanguage:{language}")
            }
            Command::SetPlayerRelation {
                player_id,
                relation,
            } => {
                format!("PlayerFriendSet:{player_id}/{}", *relation as i32)
            }
            Command::SetPortraitFrame { portrait_id } => {
                format!("PlayerSetActiveFrame:{portrait_id}")
            }
            Command::CollectDailyQuestReward { pos } => {
                format!("DailyTaskClaim:1/{}", pos + 1)
            }
            Command::CollectEventTaskReward { pos } => {
                format!("DailyTaskClaim:2/{}", pos + 1)
            }
            Command::SwapRunes {
                from,
                from_pos,
                to,
                to_pos,
            } => {
                format!(
                    "PlayerSmithSwapRunes:{}/{}/{}/{}",
                    *from as usize,
                    *from_pos + 1,
                    *to as usize,
                    *to_pos + 1
                )
            }
            Command::ChangeItemLook {
                inv,
                pos,
                raw_model_id: model_id,
            } => {
                format!(
                    "ItemChangePicture:{}/{}/{}",
                    *inv as usize,
                    pos + 1,
                    model_id
                )
            }
            Command::ExpeditionPickEncounter { pos } => {
                format!("ExpeditionProceed:{}", pos + 1)
            }
            Command::ExpeditionContinue => format!("ExpeditionProceed:1"),
            Command::ExpeditionPickReward { pos } => {
                format!("ExpeditionProceed:{}", pos + 1)
            }
            Command::ExpeditionStart { pos } => {
                format!("ExpeditionStart:{}", pos + 1)
            }
            Command::LegendaryDungeonEnter { theme } => {
                format!("IADungeonStart:{}/0", *theme as usize)
            }
            Command::LegendaryDungeonBuyBlessing { effect, keys } => {
                format!("IADungeonMerchantBuy:{}/{}", *effect as i32, *keys)
            }
            Command::LegendaryDungeonBuyCurse { effect, keys } => {
                format!(
                    "IADungeonDebuffMerchantBuy:{}/{}",
                    *effect as i32, *keys
                )
            }
            Command::LegendaryDungeonMonsterCollectKey => {
                "IADungeonInteract:60".into()
            }
            Command::LegendaryDungeonMerchantNewGoods => {
                "IADungeonInteract:50".into()
            }
            Command::LegendaryDungeonInteract { val } => {
                // Left door = 1
                // Fight Monster => 20
                // Open Chest => 40
                // Interact Special => 50
                // Run Special => 51
                // FinishFight? => 60
                // Finish Stage => 70
                format!("IADungeonInteract:{val}")
            }
            Command::LegendaryDungeonMonsterFight => {
                format!("IADungeonInteract:20")
            }
            Command::LegendaryDungeonMonsterEscape => {
                format!("IADungeonInteract:21")
            }
            Command::LegendaryDungeonEncounterInteract => {
                format!("IADungeonInteract:40")
            }
            Command::LegendaryDungeonEncounterEscape => {
                format!("IADungeonInteract:41")
            }
            Command::LegendaryDungeonEncounterLeave => {
                format!("IADungeonInteract:42")
            }
            Command::LegendaryDungeonRoomInteract => {
                format!("IADungeonInteract:50")
            }
            Command::LegendaryDungeonRoomLeave => {
                format!("IADungeonInteract:51")
            }
            Command::LegendaryDungeonForcedContinue => {
                format!("IADungeonInteract:70")
            }
            Command::LegendaryDungeonPickDoor { pos, typ } => {
                let mut id = pos + 1;
                if matches!(
                    typ,
                    DoorType::LockedDoor
                        | DoorType::DoubleLockedDoor
                        | DoorType::EpicDoor
                ) {
                    id += 4;
                }
                format!("IADungeonInteract:{id}")
            }
            Command::LegendaryDungeonPlayRPC { choice } => {
                format!("IADungeonInteract:{}", *choice as i32)
            }
            Command::LegendaryDungeonPickGem { gem_type } => {
                format!("IADungeonSelectSoulStone:{}", *gem_type as u32)
            }
            Command::LegendaryDungeonTakeItem {
                item_idx,
                inventory_to,
                item_ident,
            } => {
                format!(
                    "PlayerItemMove:401/{}/{inventory_to}/{item_ident}",
                    item_idx + 1
                )
            }
            Command::FightDungeon {
                dungeon,
                use_mushroom,
            } => match dungeon {
                Dungeon::Light(name) => {
                    if *name == LightDungeon::Tower {
                        return Err(SFError::InvalidRequest(
                            "The tower must be fought with the FightTower \
                             command",
                        ));
                    }
                    format!(
                        "PlayerDungeonBattle:{}/{}",
                        *name as usize + 1,
                        u8::from(*use_mushroom)
                    )
                }
                Dungeon::Shadow(name) => {
                    if *name == ShadowDungeon::Twister {
                        format!(
                            "PlayerDungeonBattle:{}/{}",
                            LightDungeon::Tower as u32 + 1,
                            u8::from(*use_mushroom)
                        )
                    } else {
                        format!(
                            "PlayerShadowBattle:{}/{}",
                            *name as u32 + 1,
                            u8::from(*use_mushroom)
                        )
                    }
                }
            },
            Command::FightPetOpponent {
                opponent_id,
                habitat: element,
            } => {
                format!("PetsPvPFight:0/{opponent_id}/{}", *element as u32 + 1)
            }
            Command::BrewPotion { fruit_type } => {
                format!("PlayerWitchBrewPotion:{}", *fruit_type as u8)
            }
            Command::FightPetDungeon {
                use_mush,
                habitat: element,
                enemy_pos,
                player_pet_id,
            } => {
                format!(
                    "PetsDungeonFight:{}/{}/{enemy_pos}/{player_pet_id}",
                    u8::from(*use_mush),
                    *element as u8 + 1,
                )
            }
            Command::ExpeditionSkipWait { typ } => {
                format!("ExpeditionTimeSkip:{}", *typ as u8)
            }
            Command::SetQuestsInsteadOfExpeditions { value } => {
                let value = match value {
                    ExpeditionSetting::PreferExpeditions => 'a',
                    ExpeditionSetting::PreferQuests => 'b',
                };
                format!("UserSettingsUpdate:5/{value}")
            }
            Command::HellevatorEnter => format!("GroupTournamentJoin:"),
            Command::HellevatorViewGuildRanking => {
                format!("GroupTournamentRankingOwnGroup")
            }
            Command::HellevatorFight { use_mushroom } => {
                format!("GroupTournamentBattle:{}", u8::from(*use_mushroom))
            }
            Command::HellevatorBuy {
                position,
                typ,
                price,
                use_mushroom,
            } => {
                format!(
                    "GroupTournamentMerchantBuy:{position}/{}/{price}/{}",
                    *typ as u32,
                    if *use_mushroom { 2 } else { 1 }
                )
            }
            Command::HellevatorRefreshShop => {
                format!("GroupTournamentMerchantReroll:")
            }
            Command::HallOfFameHellevatorPage { page } => {
                let per_page = 51;
                let pos = 26 + (per_page * page);
                format!("GroupTournamentRankingAllGroups:{pos}//25/25")
            }
            Command::HellevatorJoinHellAttack {
                use_mushroom,
                plain: pos,
            } => {
                format!(
                    "GroupTournamentRaidParticipant:{}/{}",
                    u8::from(*use_mushroom),
                    *pos + 1
                )
            }
            Command::HellevatorClaimDaily => {
                format!("GroupTournamentClaimDaily:")
            }
            Command::HellevatorClaimDailyYesterday => {
                format!("GroupTournamentClaimDailyYesterday:")
            }
            Command::HellevatorPreviewRewards => {
                format!("GroupTournamentPreview:")
            }
            Command::HellevatorClaimFinal => format!("GroupTournamentClaim:"),
            Command::ClaimablePreview { msg_id } => {
                format!("PendingRewardView:{msg_id}")
            }
            Command::ClaimableClaim { msg_id } => {
                format!("PendingRewardClaim:{msg_id}")
            }
            Command::BuyGoldFrame => {
                format!("PlayerGoldFrameBuy:")
            }
            Command::UpdateDungeons => format!("PlayerDungeonOpen:"),
            Command::CollectAdventsCalendar => {
                format!("AdventsCalendarClaimReward:")
            }
            Command::WorldBossEnter => format!("WorldBossEnter:"),
            Command::WorldBossUpdate => format!("WorldBossEventPoll:"),
            Command::WorldBossCollectDailyChests => {
                "WorldBossOpenChest:1".into()
            }
            Command::WorldBossCollectBattleRewards => {
                "WorldBossOpenChest:0".into()
            }
            Command::WorldBossChangeTarget { target } => {
                format!("WorldBossChangeLevel:{}", *target as usize)
            }
            Command::WorldBossBuyCatapult { length } => {
                format!("WorldBossUpgradeUnlock:{length}")
            }
            Command::WorldBossRemoveCatapult => {
                "WorldBossUpgradeDestroy:".into()
            }
            Command::WorldBossBuyUpgrade {
                offer_idx,
                use_mushrooms,
            } => {
                format!(
                    "WorldBossUpgradeBuy:{}/{}",
                    offer_idx + 1,
                    u8::from(*use_mushrooms) + 1
                )
            }
            Command::WorldBossProjectileBuy { offer_idx, amount } => {
                format!("WorldBossAmmoBuy:{}/{}", offer_idx + 1, *amount as u8)
            }
            Command::ViewLureSuggestion { suggestion } => {
                format!("PlayerGetHallOfFame:{}//0/0", suggestion.0)
            }
            Command::FortressChangeEnemy { msg_id } => {
                format!("FortressEnemy:0/{msg_id}")
            }
            Command::PlayerNewsView { news_id: id } => {
                format!("PlayerNewsView:{id}")
            }
            Command::SetClientLanguage { language } => {
                format!("UserSettingsUpdate:1/{}", language.code())
            }
        })
    }
}

macro_rules! generate_flag_enum {
    ($($variant:ident => $code:expr),*) => {
        /// The flag of a country, that will be visible in the Hall of Fame
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[allow(missing_docs)]
        pub enum Flag {
            $(
                $variant,
            )*
        }

        impl Flag {
            #[allow(unused)]
            pub(crate) fn code(self) -> &'static str {
                match self {
                    $(
                        Flag::$variant => $code,
                    )*
                }
            }

            pub(crate) fn parse(value: &str) -> Option<Self> {
                if value.is_empty() {
                    return None;
                }

                // Mapping from string codes to enum variants
                match value {
                    $(
                        $code => Some(Flag::$variant),
                    )*

                    _ => {
                        warn!("Invalid flag value: {value}");
                        None
                    }
                }
            }
        }
    };
}

// Use the macro to generate the Flag enum and its methods
// Source: https://en.wikipedia.org/wiki/ISO_3166-1_alpha-2#Officially_assigned_code_elements
generate_flag_enum! {
    Argentina => "ar",
    Australia => "au",
    Austria => "at",
    Belgium => "be",
    Bolivia => "bo",
    Brazil => "br",
    Bulgaria => "bg",
    Canada => "ca",
    Chile => "cl",
    China => "cn",
    Colombia => "co",
    Czechia => "cz",
    Denmark => "dk",
    DominicanRepublic => "do",
    Ecuador => "ec",
    ElSalvador =>"sv",
    Finland => "fi",
    France => "fr",
    Germany => "de",
    GreatBritain => "gb",
    Greece => "gr",
    Honduras => "hn",
    Hungary => "hu",
    India => "in",
    Italy => "it",
    Japan => "jp",
    Lithuania => "lt",
    Mexico => "mx",
    Netherlands => "nl",
    Panama => "pa",
    Paraguay => "py",
    Peru => "pe",
    Philippines => "ph",
    Poland => "pl",
    Portugal => "pt",
    Romania => "ro",
    Russia => "ru",
    SaudiArabia => "sa",
    Slovakia => "sk",
    SouthKorea => "kr",
    Spain => "es",
    Sweden => "se",
    Switzerland => "ch",
    Thailand => "th",
    Turkey => "tr",
    Ukraine => "ua",
    UnitedArabEmirates => "ae",
    UnitedStates => "us",
    Uruguay => "uy",
    Venezuela => "ve",
    Vietnam => "vn",

    Albania => "al",
    BosniaAndHerzegovina => "ba",
    Croatia => "cr",
    Luxembourg => "lu",

    Morocco => "ma",
    Norway => "no",
    Serbia => "rs",
    Slovenia => "sl",

    England => "en",
    Wales => "wa",
    Scotland => "sc",
    Europe => "em",
    World => "wr"
}

macro_rules! generate_language_enum {
    ($($variant:ident => $code:expr),*) => {
        /// A language that can be used for translating in-game content
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[allow(missing_docs)]
        pub enum Language {
            $(
                $variant,
            )*
        }

        impl Language {
            #[allow(unused)]
            pub(crate) fn code(self) -> &'static str {
                match self {
                    $(
                        Language::$variant => $code,
                    )*
                }
            }

            pub(crate) fn parse(value: &str) -> Option<Self> {
                if value.is_empty() {
                    return None;
                }

                // Mapping from string codes to enum variants
                match value {
                    $(
                        $code => Some(Language::$variant),
                    )*

                    _ => {
                        warn!("Invalid language value: {value}");
                        None
                    }
                }
            }
        }
    };
}

// Use the macro to generate the Language enum and its methods
// Source: https://en.wikipedia.org/wiki/ISO_639-1
// Languages supported by the in-game translation system
generate_language_enum! {
    English => "en",
    German => "de",
    French => "fr",
    Italian => "it",
    Slovak => "sk",
    Czech => "cs",
    Spanish => "es",
    Hungarian => "hu",
    Polish => "pl"
}
