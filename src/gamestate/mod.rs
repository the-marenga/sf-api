/// Arena fights against other players.
pub mod arena;
/// Character state, attributes, inventory, and equipment.
pub mod character;
/// Parsing of deed data.
pub mod deeds;
/// Light and shadow dungeons, dungeon tower, and portal.
pub mod dungeons;
/// Special events: legendary dungeon, world boss, and hellevator.
pub mod event;
/// Fortress buildings, units, and resources.
pub mod fortress;
/// Guild information, chat, raid attacks, and guild portal.
pub mod guild;
/// The idle clicker minigame.
pub mod idle;
/// Items, equipment slots, shops, and active potions.
pub mod items;
/// Contains information about the legendary dungeons event, if it is
/// currently active
pub mod pets;
/// Time-sensitive rewards, advent calendar, and lucky wheel.
pub mod rewards;
/// Social interactions: lookup, mail, hall of fames, and other entities.
pub mod social;
/// Tavern activities, quests, dice game, toilet, and expeditions.
pub mod tavern;
/// The underworld buildings, units, and souls.
pub mod underworld;
/// Unlockable features like scrapbook, blacksmith, and witch.
pub mod unlockables;

use std::{
    borrow::Borrow,
    collections::{HashMap, HashSet},
};

use chrono::{DateTime, Duration, Local, NaiveDateTime};
use enum_map::EnumMap;
/// Backwards-compatible path for the legendary dungeon module.
pub use event::legendary_dungeon;
use log::{error, warn};
use num_traits::FromPrimitive;
use strum::{EnumCount, IntoEnumIterator};

use crate::{
    command::*,
    error::*,
    gamestate::{
        arena::*, character::*, deeds::*, dungeons::*, event::*, fortress::*,
        guild::*, idle::*, items::*, rewards::*, social::*, tavern::*,
        underworld::*, unlockables::*,
    },
    misc::*,
    response::{Response, ResponseVal, Vals},
};

/// Represent the full state of the game at some point in time
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GameState {
    /// Everything, that can be considered part of the character, or his
    /// immediate surrounding and not the rest of the world
    pub character: Character,
    /// Information about quests and work
    pub tavern: Tavern,
    /// The place to fight other players
    pub arena: Arena,
    /// The last fight, that this player was involved in
    pub last_fight: Option<Fight>,
    /// Both shops. You can access a specific one either with `get()`,
    /// `get_mut()`, or `[]` and the `ShopType` as the key.
    pub shops: EnumMap<ShopType, Shop>,
    /// The average item level offered in the shops
    pub shop_item_lvl: u32,
    /// If the player is in a guild, this will contain information about it
    pub guild: Option<Guild>,
    /// Everything, that is time sensitive, like events, calendar, etc.
    pub specials: TimedSpecials,
    /// Everything, that can be found under the Dungeon tab
    pub dungeons: Dungeons,
    /// Contains information about the underworld, if it has been unlocked
    pub underworld: Option<Underworld>,
    /// Contains information about the fortress, if it has been unlocked
    pub fortress: Option<Fortress>,
    /// Information the pet collection, that a player can build over time
    pub pets: Option<Pets>,
    /// Contains information about the hellevator, if it is currently active
    pub hellevator: HellevatorEvent,
    /// Contains information about the legendary dungeons event, if it is
    /// currently active
    pub legendary_dungeon: LegendaryDungeonEvent,
    /// Contains information about the blacksmith, if it has been unlocked
    pub blacksmith: Option<Blacksmith>,
    /// Contains information about the witch, if it has been unlocked
    pub witch: Option<Witch>,
    /// Tracker for small challenges, that a player can complete
    pub achievements: Achievements,
    /// The progress of the player towards the deeds of glory
    pub deeds: Deeds,
    /// The boring idle game
    pub idle_game: Option<IdleGame>,
    /// Contains the features this char is able to unlock right now
    pub pending_unlocks: Vec<Unlockable>,
    /// Anything related to hall of fames
    pub hall_of_fames: HallOfFames,
    /// Contains both other guilds & players, that you can look at via commands
    pub lookup: Lookup,
    /// Anything you can find in the mail tab of the official client
    pub mail: Mail,
    /// Information about an upcoming, or currently running event. Basically
    /// the tab above Tavern in the official GUI
    pub special_event: Option<EventStatus>,
    /// The current state of the world boss. Note that this here does not
    /// remove itself. You should always make sure `special_event` is ongoing
    /// before acting upon any world boss information
    pub world_boss: Option<WorldBossEvent>,
    /// The language, that the player has set in the client. This will affect
    /// the language of news messages in the inbox (Mail)
    pub language: Option<Language>,
    /// The raw timestamp, that the server has sent us
    last_request_timestamp: i64,
    /// The amount of sec, that the server is ahead of us in seconds (can be
    /// negative)
    server_time_diff: i64,
}

const SHOP_N: usize = 6;

/// A shop, that you can buy items from
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Shop {
    /// The type of this shop.
    pub typ: ShopType,
    /// The items this shop has for sale
    pub items: [Item; SHOP_N],
}

impl Default for Shop {
    fn default() -> Self {
        let items = core::array::from_fn(|_| Item {
            typ: ItemType::Unknown(0),
            price: u32::MAX,
            mushroom_price: u32::MAX,
            model_id: 0,
            class: None,
            type_specific_val: 0,
            attributes: EnumMap::default(),
            gem_slot: None,
            rune: None,
            enchantment: None,
            color: 0,
            upgrade_count: 0,
            item_quality: 0,
            is_washed: false,
            full_model_id: 0,
        });

        Self {
            items,
            typ: ShopType::Magic,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Identifies a single slot in a shop.
pub struct ShopPosition {
    /// The shop the slot belongs to.
    pub typ: ShopType,
    /// The position of the slot within the shop.
    pub pos: usize,
}

impl std::fmt::Display for ShopPosition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.typ as usize, self.pos + 1)
    }
}

impl ShopPosition {
    /// The 0 based index into the backpack vec, where the item is parsed into
    #[must_use]
    pub fn shop(&self) -> ShopType {
        self.typ
    }
    /// The inventory type and position within it, where the item is stored
    /// according to previous inventory management logic. This is what you use
    /// for commands
    #[must_use]
    pub fn position(&self) -> usize {
        self.pos
    }
}

impl Shop {
    /// Creates an iterator over the inventory slots.
    pub fn iter(&self) -> impl Iterator<Item = (ShopPosition, &Item)> {
        self.items
            .iter()
            .enumerate()
            .map(|(pos, item)| (ShopPosition { typ: self.typ, pos }, item))
    }

    pub(crate) fn parse(
        data: &Vals<'_>,
        typ: ShopType,
    ) -> Result<Shop, SFError> {
        let mut shop = Shop {
            typ,
            ..Default::default()
        };
        for (chunk, item) in data.chunks(ITEM_PARSE_LEN).zip(&mut shop.items) {
            let Some(p_item) = Item::parse(&chunk)? else {
                return Err(SFError::ParsingError(format!(
                    "{}: {}",
                    "shop item",
                    format_args!("{chunk:?}")
                )));
            };
            *item = p_item;
        }
        Ok(shop)
    }
}

impl GameState {
    /// Constructs a new `GameState` from the provided response. The response
    /// has to be the login response from a `Session`.
    ///
    /// # Errors
    /// If the response contains any errors, or does not contain enough
    /// information about the player to build a full `GameState`, this will
    /// return a `ParsingError`, or `TooShortResponse` depending on the
    /// exact error
    pub fn new(response: Response) -> Result<Self, SFError> {
        let mut res = Self::default();
        res.update(response)?;
        res.ensure_loaded()?;
        Ok(res)
    }

    /// Constructs a new `GameState` in a `Box` from the provided response.
    ///
    /// The default state is boxed before being updated, so the finished state
    /// is never moved out of the box.
    ///
    /// # Errors
    /// Same as [`Self::new`].
    pub fn new_boxed(response: Response) -> Result<Box<Self>, SFError> {
        let mut res = Box::new(Self::default());
        res.update(response)?;
        res.ensure_loaded()?;
        Ok(res)
    }

    fn ensure_loaded(&self) -> Result<(), SFError> {
        if self.character.level == 0 || self.character.name.is_empty() {
            return Err(SFError::ParsingError(
                "response did not contain full player state".to_string(),
            ));
        }
        Ok(())
    }

    /// Updates the players information with the new data received from the
    /// server. Any error that is encounters terminates the update process
    ///
    /// # Errors
    /// Mainly returns `ParsingError` if the response does not exactly follow
    /// the expected length, type and layout
    pub fn update<R: Borrow<Response>>(
        &mut self,
        response: R,
    ) -> Result<(), SFError> {
        let response = response.borrow();
        let new_vals = response.values();
        // Because the conversion of all other timestamps relies on the servers
        // timestamp, this has to be set first
        if let Some(ts) = new_vals.get("timestamp").copied() {
            let ts = ts.into("server time stamp")?;
            let server_time = DateTime::from_timestamp(ts, 0).ok_or(
                SFError::ParsingError(format!(
                    "{}: {}",
                    "server time stamp", ts
                )),
            )?;
            self.server_time_diff = (server_time.naive_utc()
                - response.received_at())
            .num_seconds();
            self.last_request_timestamp = ts;
        }
        let server_time = self.server_time();

        self.last_fight = None;
        self.mail.open_claimable = None;

        let mut other_player: Option<OtherPlayer> = None;
        let mut other_guild: Option<OtherGuild> = None;

        let mut errors = vec![];
        for (key, val) in new_vals.iter().map(|(a, b)| (*a, *b)) {
            let res = self.apply_update_key(
                key,
                val,
                &mut other_player,
                &mut other_guild,
                server_time,
                new_vals,
            );
            if let Err(err) = res {
                errors.push(err);
            }
        }

        if let Some(og) = other_guild {
            self.lookup.guilds.insert(og.name.clone(), og);
        }
        if let Some(other_player) = other_player {
            self.lookup.insert_lookup(other_player);
        }

        // Dungeon portal is unlocked with level 99
        if self.dungeons.portal.is_some() && self.character.level < 99 {
            self.dungeons.portal = None;
        }

        if let Some(pets) = &self.pets
            && pets.rank == 0
        {
            self.pets = None;
        }
        if let Some(t) = &self.guild
            && t.name.is_empty()
        {
            self.guild = None;
        }
        if self.fortress.is_some() && self.character.level < 25 {
            self.fortress = None;
        }
        if let Some(fortress) = &mut self.fortress {
            for (typ, unit) in &mut fortress.units {
                let building_lvl =
                    fortress.buildings.get(typ.training_building()).level;
                let limit_modifier = match typ {
                    FortressUnitType::Magician => 1,
                    FortressUnitType::Archer => 2,
                    FortressUnitType::Soldier => 3,
                };
                unit.limit = building_lvl * limit_modifier;
            }
        }

        if let Some(t) = &self.underworld
            && t.buildings[UnderworldBuildingType::HeartOfDarkness].level < 1
        {
            self.underworld = None;
        }

        // Witch is automatically unlocked with level 66
        if self.witch.is_some() && self.character.level < 66 {
            self.witch = None;
        }

        match errors.len() {
            0 => Ok(()),
            1 => Err(errors.remove(0)),
            _ => Err(SFError::NestedError(errors)),
        }
    }

    pub(crate) fn update_tower(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        const BLOCK_OFFSET: usize = 3;

        data.ignore(0, "own player id");
        data.ignore(1, "always 0");
        data.ignore(2, "always 100");

        let companions = self.dungeons.companions.get_or_insert_default();
        for (i, class) in CompanionClass::iter().enumerate() {
            let start = BLOCK_OFFSET + i * underworld::TOWER_BLOCK_LEN;
            companions[class].update(
                &data.window(start..start + underworld::TOWER_BLOCK_LEN),
            );
        }

        let underworld = self.underworld.get_or_insert_default();
        for (i, unit) in underworld.units.values_mut().enumerate() {
            let start =
                BLOCK_OFFSET + (i + 1) * underworld::TOWER_BLOCK_LEN - 5;
            unit.update(&data.window(start..start + 4));
        }
        let tail =
            BLOCK_OFFSET + CompanionClass::COUNT * underworld::TOWER_BLOCK_LEN;
        underworld.update(
            &data.window(tail..underworld::TOWER_RESPONSE_LEN),
            server_time,
        );
        data.ignore(
            underworld::TOWER_RESPONSE_LEN..data.len(),
            "extra tower values",
        );
    }

    pub(crate) fn update_character_save(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.character.update(data, server_time);
        self.guild.get_or_insert_default().portal.damage_bonus =
            data.u8_or(26, 0);
        self.dungeons.portal.get_or_insert_default().player_hp_bonus =
            data.u16_or(28, 0);
    }

    pub(crate) fn update_character_status(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        data.ignore(0, "unknown character status value");
        self.tavern.current_action = CurrentAction::parse(
            data.i64_or(1, 0),
            data.i64_or(2, 0),
            data.server_time_opt(3, server_time),
        );
        // Index 4 contains the current action start.
        data.ignore(4, "current action start");

        self.tavern.beer_max = data.u8_or(5, 0);
        self.tavern.thirst_for_adventure_sec = data.u32_or(6, 0);
        self.tavern.beer_drunk = data.u8_or(7, 0);
        self.specials.calendar.collected = data.usize_or(8, 245);
        self.specials.calendar.next_possible =
            data.server_time_opt(9, server_time);
        data.ignore(10..20, "unmodelled character status values");

        self.pets.get_or_insert_default().next_free_exploration =
            data.server_time_opt(20, server_time);
        self.dungeons.next_free_fight = data.server_time_opt(21, server_time);

        let healing_start = data.server_time_opt(22, server_time);
        if let Some(start) = healing_start {
            self.legendary_dungeon
                .active
                .get_or_insert_default()
                .healing_start = Some(start);
        } else if let Some(active) = self.legendary_dungeon.active.as_mut() {
            active.healing_start = None;
        }

        data.ignore(23..data.len(), "extra character status values");
    }

    pub(crate) fn update_resources(&mut self, res: &Vals<'_>) {
        res.ignore(0, "unknown resource value");
        self.character.mushrooms = res.u32_or(1, 0);
        self.character.silver = res.u64_or(2, 0);
        self.specials.wheel.lucky_coins = res.u32_or(3, 0);
        self.tavern.quicksand_glasses = res.u32_or(4, 0);
        res.ignore(6, "unused resource value");
        res.ignore(8, "unused resource value");

        let bs = self.blacksmith.get_or_insert_with(Default::default);
        bs.metal = res.u64_or(9, 0);
        bs.arcane = res.u64_or(10, 0);

        let fortress = self.fortress.get_or_insert_with(Default::default);
        fortress
            .resources
            .get_mut(FortressResourceType::Wood)
            .current = res.u64_or(5, 0);
        fortress
            .resources
            .get_mut(FortressResourceType::Stone)
            .current = res.u64_or(7, 0);

        let pets = self.pets.get_or_insert_with(Default::default);
        for (e_pos, element) in HabitatType::iter().enumerate() {
            pets.habitats.get_mut(element).fruits = res.u16_or(12 + e_pos, 0);
        }

        self.underworld
            .get_or_insert_with(Default::default)
            .souls_current = res.u64_or(11, 0);
        res.ignore(17..res.len(), "extra resource values");
    }

    /// Returns the time of the server. This is just an 8 byte copy behind the
    /// scenes, so feel free to NOT cache/optimize calling this in any way
    #[must_use]
    pub fn server_time(&self) -> ServerTime {
        ServerTime(self.server_time_diff)
    }

    /// Given a header value like "fight4", this would give you the
    /// corresponding fight[3]. In case that does not exist, it will be created
    /// w/ the default
    #[must_use]
    fn get_fight(&mut self, header_name: &str) -> &mut SingleFight {
        let id = fight_no_from_header(header_name);
        let fights =
            &mut self.last_fight.get_or_insert_with(Default::default).fights;

        if fights.len() < id {
            fights.resize(id, SingleFight::default());
        }
        #[allow(clippy::unwrap_used)]
        fights.get_mut(id - 1).unwrap()
    }

    /// Updates the gamestate with the given key and value
    #[allow(clippy::match_same_arms)]
    fn apply_update_key(
        &mut self,
        key: &str,
        val: ResponseVal<'_>,
        other_player: &mut Option<OtherPlayer>,
        other_guild: &mut Option<OtherGuild>,
        server_time: ServerTime,
        all_values: &HashMap<&str, ResponseVal<'_>>,
    ) -> Result<(), SFError> {
        match key {
            "timestamp" => {
                // Handled above
            }
            "Success" | "sucess" => {
                // Whatever we did worked. Note that the server also
                // sends this for bad requests from time to time :)
            }
            "login count" | "sessionid" | "cryptokey" | "cryptoid" => {
                // Should already be handled when receiving the response
            }
            "preregister"
            | "languagecodelist"
            | "tracking"
            | "skipvideo"
            | "webshopid"
            | "cidstring"
            | "mountexpired"
            | "tracking_netto"
            | "tracking_coins"
            | "tutorial_game_entry" => {
                // Stuff that looks irrellevant
            }
            "ownplayername" => {
                self.character.name.set(val.as_str());
            }
            "owndescription" => {
                self.character.description = from_sf_string(val.as_str());
            }
            "wagesperhour" => {
                self.tavern.guard_wage = val.into("tavern wage")?;
            }
            "skipallow" => {
                let raw_skip = val.into::<i32>("skip allow")?;
                self.tavern.mushroom_skip_allowed = raw_skip != 0;
            }
            "cryptoid not found" => return Err(SFError::ConnectionError),
            "ownplayersave" => {
                // Goodbye old friend...
            }
            "owngroupname" => self
                .guild
                .get_or_insert_with(Default::default)
                .name
                .set(val.as_str()),
            "sfhomeid" => {}
            "backpack" => {
                self.character.inventory.update(&val.list())?;
            }
            "itemlevelshop" => {
                self.shop_item_lvl = val.into("shop lvl")?;
            }
            "storeitemsshakes" => {
                *self.shops.get_mut(ShopType::Weapon) =
                    Shop::parse(&val.list(), ShopType::Weapon)?;
            }
            "questofferitems" => self.tavern.update_quest_items(&val.list())?,
            "toiletstate" => {
                Toilet::update_sacrifices(&val.list(), &mut self.tavern.toilet);
            }
            "companionequipment" => {
                self.dungeons.update_companion_equipment(&val.list())?;
            }
            "storeitemsfidget" => {
                *self.shops.get_mut(ShopType::Magic) =
                    Shop::parse(&val.list(), ShopType::Magic)?;
            }
            "ownplayersaveequipment" => {
                self.character.equipment.update(&val.list())?;
            }
            "systemmessagelist" => {}
            "newslist" => {
                self.mail.update_news_inbox(&val.list_by(';'), server_time);
            }
            "dummieequipment" => {
                self.character.mannequin = Some(Equipment::parse(&val.list())?);
            }
            "owntower" => {
                self.update_tower(&val.list(), server_time);
            }
            "owngrouprank" => {
                self.guild.get_or_insert_with(Default::default).rank =
                    val.into("group rank")?;
            }
            "owngroupattack" | "owngroupdefense" => {
                // Annoying
            }
            "owngrouprequirement" | "othergrouprequirement" => {
                // TODO:
            }
            "owngroupsave" => {
                self.guild
                    .get_or_insert_with(Default::default)
                    .update_group_save(&val.list(), server_time);
            }
            "owngroupmember" => self
                .guild
                .get_or_insert_with(Default::default)
                .update_member_names(&val.list_by(',')),
            "owngrouppotion" => {
                self.guild
                    .get_or_insert_with(Default::default)
                    .update_member_potions(&val.list_by(','));
            }
            "unitprice" => {
                self.fortress
                    .get_or_insert_with(Default::default)
                    .update_unit_prices(&val.list());
            }
            "dicestatus" => self.tavern.dice_game.update_status(&val.list()),
            "dicereward" => self.tavern.dice_game.update_reward(&val.list())?,
            "chathistory" => {
                self.guild.get_or_insert_with(Default::default).chat =
                    ChatMessage::parse_messages(val.as_str());
            }
            "chatwhisper" => {
                self.guild.get_or_insert_with(Default::default).whispers =
                    ChatMessage::parse_messages(val.as_str());
            }
            "upgradeprice" => {
                self.fortress
                    .get_or_insert_with(Default::default)
                    .update_unit_upgrade_info(&val.list());
            }
            "unitlevel" => {
                self.fortress
                    .get_or_insert_with(Default::default)
                    .update_levels(&val.list());
            }
            "fortressprice" => {
                self.fortress
                    .get_or_insert_with(Default::default)
                    .update_prices(&val.list());
            }
            "Arenarank" => {
                if let Some(uw) = self.underworld.as_mut() {
                    uw.lure_suggestion =
                        val.as_str().parse::<u32>().ok().map(LureSuggestion);
                }
            }
            "witch" => {
                val.list().ignore_all("old witch data without price");
            }
            "witchshop" => {
                self.witch
                    .get_or_insert_with(Default::default)
                    .update(&val.list())?;
            }
            "underworldupgradeprice" => {
                self.underworld
                    .get_or_insert_with(Default::default)
                    .update_underworld_unit_prices(&val.list());
            }
            "unlockfeature" => {
                self.pending_unlocks = Unlockable::parse(&val.list())?;
            }
            "dungeonprogresslight" => self
                .dungeons
                .update_progress(&val.list(), DungeonType::Light),
            "dungeonprogressshadow" => self
                .dungeons
                .update_progress(&val.list(), DungeonType::Shadow),
            "portalprogress" => {
                self.dungeons
                    .portal
                    .get_or_insert_with(Default::default)
                    .update(&val.list(), server_time);
            }
            "owntowerlevel" => {
                val.list().ignore_all("already in dungeons");
            }
            "serverversion" => {
                // Handled in session
            }
            "stoneperhournextlevel" => {
                self.fortress
                    .get_or_insert_with(Default::default)
                    .resources
                    .get_mut(FortressResourceType::Stone)
                    .production
                    .per_hour_next_lvl = val.into("stone next lvl")?;
            }
            "woodperhournextlevel" => {
                self.fortress
                    .get_or_insert_with(Default::default)
                    .resources
                    .get_mut(FortressResourceType::Wood)
                    .production
                    .per_hour_next_lvl = val.into("wood next lvl")?;
            }
            "shadowlevel" | "dungeonlevel" => {
                val.list().ignore_all("we just look at the db");
            }
            "gttime" => {
                self.hellevator.update_time(&val.list(), server_time);
            }
            "gtsave" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .update(&val.list(), server_time);
            }
            "eventstatus" => {
                self.special_event =
                    Some(EventStatus::parse(&val.list(), server_time));
            }
            "wbcharacter" => {
                self.world_boss
                    .get_or_insert_default()
                    .update(&val.list(), server_time);
            }
            "wbtower" => {
                self.world_boss.get_or_insert_default().battle =
                    Some(WorldBossBattle::parse(&val.list()));
            }
            "wbupgradestore" => {
                self.world_boss
                    .get_or_insert_default()
                    .update_upgrade_store(&val.list());
            }
            "wbammostore" => {
                self.world_boss
                    .get_or_insert_default()
                    .update_ammo_store(&val.list());
            }
            "wbammo" => {
                // Special ammo
                self.world_boss.get_or_insert_default().projectile =
                    WorldBossProjectile::parse(&val.list());
            }
            "wbupgrade" => {
                self.world_boss.get_or_insert_default().catapult =
                    WorldBossCatapult::parse(&val.list(), server_time);
            }
            "wbrankinginternationalmax" => {
                self.world_boss
                    .get_or_insert_default()
                    .max_international_ranks = val.into("wb int rank max").ok();
            }
            "wbrankingworldmax" => {
                self.world_boss.get_or_insert_default().max_world_ranks =
                    val.into("wb int rank world max").ok();
            }
            "wbrankingfightermax" => {
                self.world_boss.get_or_insert_default().max_fighter_ranks =
                    val.into("wb int rank fighter max").ok();
            }
            "wbdailychests" => {
                self.world_boss
                    .get_or_insert_default()
                    .update_daily_chests(&val.list());
            }
            "maxrank" => {
                self.hall_of_fames.players_total = val.into("player count")?;
            }
            "achievement" => {
                self.achievements.update(&val.list())?;
            }
            "groupskillprice" => {
                self.guild
                    .get_or_insert_with(Default::default)
                    .update_group_prices(&val.list());
            }
            "soldieradvice" => {
                let advice: u16 = val.into("soldier advice")?;
                if advice > 0 {
                    other_player
                        .get_or_insert_default()
                        .fortress
                        .get_or_insert_default()
                        .soldier_advice = advice;
                }
                // Replaced
            }
            "owngroupdescription" => self
                .guild
                .get_or_insert_with(Default::default)
                .update_description_embed(val.as_str()),
            "idle" => {
                self.idle_game =
                    IdleGame::parse_idle_game(&val.list(), server_time);
            }
            "resources" => {
                self.update_resources(&val.list());
            }
            "chattime" => {
                // let _chat_time = server_time
                //     .convert_to_local(val.into("chat time")?, "chat
                // time"); Pretty sure this is the time something last
                // happened in chat, but nobody cares and messages have a
                // time
            }
            "maxpetlevel" => {
                self.pets.get_or_insert_with(Default::default).max_pet_level =
                    val.into("max pet lvl")?;
            }
            "otherdescription" => {
                other_player
                    .get_or_insert_with(Default::default)
                    .description = from_sf_string(val.as_str());
            }
            "otherplayergroupname" => {
                let guild =
                    Some(val.as_str().to_string()).filter(|a| !a.is_empty());
                other_player.get_or_insert_with(Default::default).guild = guild;
            }
            "otherplayername" => {
                other_player
                    .get_or_insert_with(Default::default)
                    .name
                    .set(val.as_str());
            }
            "otherplayersaveequipment" => {
                other_player.get_or_insert_with(Default::default).equipment =
                    Equipment::parse(&val.list())?;
            }
            "fortresspricereroll" => {
                let data = val.list();
                self.fortress
                    .get_or_insert_with(Default::default)
                    .opponent_reroll_price = data.u64_or(0, 0);
            }
            "fortresswalllevel" => {
                let data = val.list();
                self.fortress
                    .get_or_insert_with(Default::default)
                    .wall_combat_lvl = data.u16_or(0, 0);
            }
            "dragongoldbonus" => {
                self.character.mount_dragon_refund = val.into("dragon gold")?;
            }
            "wheelresult" => {
                // NOTE: These are the reqs to unlock the upgrade, not a
                // check if it is actually upgraded
                let upgraded = self.character.level >= 95
                    && self.pets.is_some()
                    && self.underworld.is_some();
                self.specials.wheel.update_result(&val.list(), upgraded)?;
            }
            "dailyreward" => {
                val.list().ignore_all("daily reward is no longer used");
            }
            "calenderreward" => {
                val.list().ignore_all("calendar reward is no longer used");
            }
            "oktoberfest" => {
                // Not sure if this is still used, but it seems to just be
                // empty.
                if !val.as_str().is_empty() {
                    warn!("oktoberfest response is not empty: {val}");
                }
            }
            "usersettings" => {
                // Contains language and flag settings
                let vals = &val.as_str().split('/').collect::<Vec<_>>();
                let client_lang = vals.first().ok_or_else(|| {
                    SFError::ParsingError(format!(
                        "Too short response for client lang at [0]: {vals:?}"
                    ))
                })?;
                self.language = Language::parse(client_lang);

                let questing_setting = vals.get(4).ok_or_else(|| {
                    SFError::ParsingError(format!(
                        "Too short response for questing setting at [4]: \
                         {vals:?}"
                    ))
                })?;
                let v = match *questing_setting {
                    "a" => ExpeditionSetting::PreferExpeditions,
                    "0" | "b" => ExpeditionSetting::PreferQuests,
                    x => {
                        error!("Weird expedition settings: {x}");
                        ExpeditionSetting::PreferQuests
                    }
                };
                self.tavern.questing_preference = v;
            }
            "mailinvoice" => {
                // Incomplete email address
            }
            "calenderinfo" => {
                // This is twice in the original response.
                // This API sucks LMAO
                self.specials.calendar.update_rewards(&val.list());
            }
            "othergroupattack" => {
                other_guild.get_or_insert_with(Default::default).attacks =
                    Some(val.to_string());
            }
            "othergroupdefense" => {
                other_guild
                    .get_or_insert_with(Default::default)
                    .defends_against = Some(val.to_string());
            }
            "inboxcapacity" => {
                self.mail.inbox_capacity = val.into("inbox cap")?;
            }
            "magicregistration" => {
                // Pretty sure this means you have not provided a pw or
                // mail. Just a name and clicked play
            }
            "Ranklistplayer" => {
                self.hall_of_fames.update_players(&val.list_by(';'));
            }
            "ranklistgroup" => {
                self.hall_of_fames.update_guilds(&val.list_by(';'));
            }
            "maxrankgroup" => {
                self.hall_of_fames.guilds_total = Some(val.into("guild max")?);
            }
            "maxrankPets" => {
                self.hall_of_fames.pets_total = Some(val.into("pet rank max")?);
            }
            "RanklistPets" => {
                self.hall_of_fames.update_pets(&val.list_by(';'));
            }
            "ranklistfortress" | "Ranklistfortress" => {
                self.hall_of_fames.update_fortresses(&val.list_by(';'));
            }
            "ranklistunderworld" => {
                self.hall_of_fames.update_underworlds(&val.list_by(';'));
            }
            "gamblegoldvalue" => {
                self.tavern.gamble_result =
                    Some(GambleResult::SilverChange(val.into("gold gamble")?));
            }
            "gamblecoinvalue" => {
                self.tavern.gamble_result = Some(GambleResult::MushroomChange(
                    val.into("gold gamble")?,
                ));
            }
            "maxrankFortress" => {
                self.hall_of_fames.fortresses_total =
                    Some(val.into("fortress max")?);
            }
            "underworldprice" => self
                .underworld
                .get_or_insert_with(Default::default)
                .update_building_prices(&val.list()),
            "owngroupknights" => self
                .guild
                .get_or_insert_with(Default::default)
                .update_group_knights(&val.list_by(',')),
            "friendlist" => {
                self.character
                    .update_relations(&Vals::by(val.as_str(), ';'));
            }
            "legendaries" => {
                if val.as_str().chars().any(|a| a != 'A') {
                    warn!("Found a legendaries value, that is not just AAA..");
                }
            }
            "smith" => {
                self.blacksmith
                    .get_or_insert_with(Default::default)
                    .update(&val.list(), server_time)?;
            }
            "fortressGroupPrice" => {
                self.fortress
                    .get_or_insert_with(Default::default)
                    .hall_of_knights_upgrade_price =
                    FortressCost::parse(&val.list());
            }
            "goldperhournextlevel" => {
                // I dont think this matters
            }
            "underworldmaxsouls" => {
                // This should already be in resources
            }
            "dailytaskrewardpreview" => {
                self.specials.tasks.daily.update_rewards(&val.list());
            }
            "expeditionevent" => {
                self.tavern
                    .expeditions
                    .update_event(&val.list(), server_time);
            }
            "expeditions" => {
                self.tavern.expeditions.update_available(&val.list());
            }
            "expeditionrewardresources" => {
                val.list()
                    .ignore_all("expedition reward resources are not modelled");
            }
            "expeditionreward" => {
                val.list().ignore_all("expedition rewards are not modelled");
            }
            "expeditionrewarditems" => {
                val.list()
                    .ignore_all("expedition reward items are not modelled");
            }
            "expeditionmonster" => {
                let data = val.list();
                let boss = ExpeditionBoss::parse(&data)?;
                self.tavern.expeditions.active.get_or_insert_default().boss =
                    boss;
            }
            "expeditionhalftime" => {
                self.tavern.expeditions.update_halftime(&val.list())?;
            }
            "expeditionstate" => {
                let data = val.list();
                let mut exp =
                    self.tavern.expeditions.active.take().unwrap_or_default();
                exp.update_state(&data, server_time);
                self.tavern.expeditions.active = Some(exp);
            }
            "expeditioncrossroad" => {
                let data = val.list();
                self.tavern
                    .expeditions
                    .active
                    .get_or_insert_default()
                    .update_encounters(&data);
            }
            "eventtasklist" => {
                self.specials.tasks.event.update_tasks(&val.list());
            }
            "eventtaskrewardpreview" => {
                self.specials.tasks.event.update_rewards(&val.list());
            }
            "dailytasklist" => {
                self.specials.tasks.daily.update_tasks(&val.list());
            }
            "eventtaskinfo" => {
                self.specials
                    .tasks
                    .event
                    .update_info(&val.list(), server_time);
            }
            "scrapbook" => {
                self.character.scrapbook = ScrapBook::parse(&val.list());
            }
            "dungeonfaces" | "shadowfaces" => {
                val.list().ignore_all(
                    "dungeon fight reward, already handled in fight parsing",
                );
            }
            "messagelist" => {
                self.mail.update_inbox(&val.list_by(';'), server_time);
            }
            "messagetext" => {
                self.mail.open_msg = Some(from_sf_string(val.as_str()));
            }
            "combatloglist" => {
                self.mail.update_combat_log(&val.list_by(';'), server_time);
            }
            "maxupgradelevel" => {
                self.fortress
                    .get_or_insert_with(Default::default)
                    .building_max_lvl = val.into("max upgrade lvl")?;
            }
            "singleportalenemylevel" => {
                // This is the level of the floor you already fought, not the
                // enemy you are about to face (which sits one floor higher).
                // The server never sends the upcoming enemy's level.
                val.list().ignore_all("portal floor already fought");
            }
            "ownpetsstats" => {
                self.pets
                    .get_or_insert_with(Default::default)
                    .update_pet_stat(&val.list());
            }
            "ownpets" => {
                self.pets
                    .get_or_insert_with(Default::default)
                    .update(&val.list(), server_time)?;
            }
            "petsdefensetype" => {
                let pet_id = val.into("pet def typ")?;
                self.pets
                    .get_or_insert_with(Default::default)
                    .opponent
                    .habitat = Some(HabitatType::from_typ_id(pet_id).ok_or(
                    SFError::ParsingError(format!(
                        "{}: {}",
                        "pet def typ",
                        format_args!("{pet_id}")
                    )),
                )?);
            }
            "otherplayersavecharacter" => {
                other_player
                    .get_or_insert_default()
                    .update(&val.list(), server_time)?;
            }
            "otherplayersavepotions" => {
                other_player.get_or_insert_default().active_potions =
                    items::parse_active_potions(&val.list(), server_time);
            }
            "otherplayer" => {
                let data = val.list();
                data.ignore(0..166, "deprecated other-player values");
                let joined = data.server_time(166, server_time)?;
                data.ignore(
                    167..data.len(),
                    "extra deprecated other-player values",
                );
                #[allow(deprecated)]
                {
                    other_player.get_or_insert_default().guild_joined = joined;
                }
            }
            "otherplayerfriendstatus" => {
                other_player
                    .get_or_insert_with(Default::default)
                    .relationship = warning_parse(
                    val.into::<i32>("other friend")?,
                    "other friend",
                    FromPrimitive::from_i32,
                )
                .unwrap_or_default();
            }
            "otherplayerpetbonus" => {
                other_player
                    .get_or_insert_with(Default::default)
                    .update_pet_bonus(&val.list())?;
            }
            "otherplayerunitlevel" => {
                other_player
                    .get_or_insert_with(Default::default)
                    .update_unit_levels(&val.list());
            }
            "petsrank" => {
                self.pets.get_or_insert_with(Default::default).rank =
                    val.into("pet rank")?;
            }

            "maxrankUnderworld" => {
                self.hall_of_fames.underworlds_total =
                    Some(val.into("mrank under")?);
            }
            "otherplayerfortressrank" => {
                match val.into::<i64>("other player fortress rank")? {
                    ..=-1 => {}
                    x => {
                        let rank = x.try_into().unwrap_or(1);
                        other_player
                            .get_or_insert_default()
                            .fortress
                            .get_or_insert_default()
                            .rank = rank;
                    }
                }
            }
            "workreward" => {
                val.list().ignore_all("work rewards are not modelled");
            }
            x if x.starts_with("winnerid") => {
                // For all winnerid's, except the last one, the winnerid
                // value contains the fightversion as well
                let raw_winner_id = val
                    .as_str()
                    .split_once(|a: char| !a.is_ascii_digit())
                    .map_or(val.as_str(), |a| a.0);
                if let Ok(winner_id) = raw_winner_id.parse() {
                    self.get_fight(x).winner_id = winner_id;
                } else {
                    error!("Invalid winner id: {raw_winner_id}");
                }
            }
            "fightresult" => {
                self.last_fight
                    .get_or_insert_with(Default::default)
                    .update_result(&val.list())?;
                // Note: The sub_key from this, can improve fighter parsing
            }
            "battlerewarditem" => {
                if let Some(item) = Item::parse(&val.list())? {
                    self.last_fight
                        .get_or_insert_with(Default::default)
                        .item_won = Some(item);
                }
            }
            x if x.starts_with("fightheader") => {
                self.get_fight(x).update_fighters(&val.list());
            }
            "fightgroups" => {
                let fight =
                    self.last_fight.get_or_insert_with(Default::default);
                fight.update_groups(&val.list_by(','));
            }
            "fightadditionalplayers" => {
                // This should be players in guild battles, that have not
                // participapted. I dont think this matters
            }
            "fightversion" => {
                // This key is unreliable and partially merged into
                // winnerid, so I just parse this in the fight response
                // below, where it is actually used
            }
            x if x.starts_with("fight") && x.len() <= 7 => {
                let fight_version: u32 = all_values
                    .get("fightversion")
                    .and_then(|v| v.as_str().parse().ok())
                    .unwrap_or(1);
                let fight = self.get_fight(x);
                fight.update_rounds(&val.list(), fight_version);
            }
            "othergroupname" => {
                other_guild
                    .get_or_insert_with(Default::default)
                    .name
                    .set(val.as_str());
            }
            "othergrouprank" => {
                other_guild.get_or_insert_with(Default::default).rank =
                    val.into("other group rank")?;
            }
            "othergroupfightcost" => {
                other_guild.get_or_insert_with(Default::default).attack_cost =
                    val.into("other group fighting cost")?;
            }
            "othergroupmember" => {
                other_guild
                    .get_or_insert_with(Default::default)
                    .update_member_names(&val.list_by(','));
            }
            "othergroupdescription" => {
                let guild = other_guild.get_or_insert_with(Default::default);
                let (emblem, desc) =
                    val.as_str().split_once('§').unwrap_or(("", val.as_str()));

                guild.emblem.update(emblem);
                guild.description = from_sf_string(desc);
            }
            "othergroup" => {
                other_guild
                    .get_or_insert_with(Default::default)
                    .update(&val.list(), server_time)?;
            }
            "reward" => {
                // This is the task reward, which you should already know
                // from collecting
                val.list().ignore_all("task reward is already known");
            }
            "rewardsubevents" => {
                val.list().ignore_all("events are already known");
            }
            "gtdailypoints" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .guild_points_today = val.into("gtdaily").unwrap_or(0);
            }
            "gtchest" => {
                // 2500/0/5000/1/7500/2/10000/0/12500/1/15000/2/17500/0/
                // 20000/1/22500/2/25000/0/27500/1/30000/2/32500/0/35000/1/
                // 37500/2/40000/0/42500/1/45000/2/47500/0/50000/1/57500/2/
                // 65000/0/72500/1/80000/2/87500/0/95000/1/102500/2/110000/
                // 0/117500/1/125000/2/137500/0/150000/1/162500/2/175000/0/
                // 187500/1/200000/2/212500/0/225000/1/237500/2/250000/0/
                // 272500/1/295000/2/317500/0/340000/1/362500/2/385000/0/
                // 407500/1/430000/2/452500/0/475000/1
                val.list().ignore_all("unmodelled hellevator chest data");
            }
            "gtraidparticipants" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .update_raid_participants(&val.list(), |floor| {
                        &mut floor.today_assigned
                    });
            }
            "gtraidparticipantsyesterday" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .update_raid_participants(&val.list(), |floor| {
                        &mut floor.yesterday_assigned
                    });
            }
            "gtrank" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .update_ranks(&val.list());
            }
            "gtrankingmax" => {
                self.hall_of_fames.hellevator_total =
                    val.into("gt rank max").ok();
            }
            "gtrankingsinglemax" => {
                self.hall_of_fames.hellevator_player_total =
                    val.into("gt rank single max").ok();
            }
            "gtbracketlist" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .update_brackets(&val.list());
            }
            "gtbracketsinglelist" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .update_player_brackets(&val.list());
            }
            "gtraidfights" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .update_raid_fights(&val.list(), server_time);
            }
            "gtmonsterreward" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .update_monster_rewards(&val.list());
            }
            "gtdailyreward" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .rewards_today = HellevatorDailyReward::parse(&val.list());
            }
            "gtdailyrewardnext" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .rewards_next = HellevatorDailyReward::parse(&val.list());
            }
            "gtdailyrewardyesterday" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .rewards_yesterday =
                    HellevatorDailyReward::parse(&val.list());
            }
            "gtdailyrewardclaimed" => {
                if let Some(hellevator) = self.hellevator.active.as_mut() {
                    // This response key is sent when either yesterday's or
                    // today's daily reward was claimed. To check whether
                    // yesterday's daily reward was claimed, we check if
                    // "gtdailyreward" is missing in the response, since it
                    // is only included if today's daily reward was claimed.
                    if !all_values.contains_key("gtdailyreward") {
                        // The game doesn't update this value itself, so we
                        // do it manually.
                        hellevator.rewards_yesterday = None;
                    }
                }
            }
            "gtranking" => {
                self.hall_of_fames
                    .update_hellevator(&Vals::by(val.as_str(), ';'));
            }
            "gtpreviewreward" | "gtpreviewrewardsingle" => {
                // TODO: these are the previews of the rewards per rank
                // 1:17/0/1/16/0/1/8/1/64200/9/1/96300/4/1/3201877800/,2:18/
                // 0/1/16/0/1/8/1/64200/9/1/96300/4/1/3201877800/,3:19/0/1/
                // 16/0/1/8/1/64200/9/1/96300/4/1/3201877800/,4:16/0/1/8/1/
                // 61632/9/1/92448/4/1/3041783910/,5:16/0/1/8/1/59064/9/1/
                // 88596/4/1/2881690020/,6:16/0/1/8/1/56496/9/1/84744/4/1/
                // 2721596130/,7:16/0/1/8/1/53928/9/1/80892/4/1/2561502240/,
                // 8:16/0/1/8/1/51360/9/1/77040/4/1/2401408350/,9:16/0/1/8/
                // 1/48792/9/1/73188/4/1/2241314460/,10:16/0/1/8/1/46224/9/
                // 1/69336/4/1/2241314460/,11:16/0/1/8/1/43656/9/1/65484/4/
                // 1/2081220570/,12:16/0/1/8/1/41088/9/1/61632/4/1/
                // 2081220570/,13:16/0/1/8/1/38520/9/1/57780/4/1/1921126680/
                // ,14:16/0/1/8/1/35952/9/1/53928/4/1/1921126680/,15:16/0/1/
                // 8/1/33384/9/1/50076/4/1/1761032790/,16:16/0/1/8/1/30816/
                // 9/1/46224/4/1/1761032790/,17:8/1/28248/9/1/42372/4/1/
                // 1600938900/,18:8/1/25680/9/1/38520/4/1/1600938900/,19:4/
                // 1/1440845010/,20:4/1/1280751120/,21:4/1/1120657230/,22:4/
                // 1/960563340/,23:4/1/800469450/,24:4/1/640375560/,25:4/1/
                // 480281670/,
                val.list()
                    .ignore_all("unmodelled hellevator preview rewards");
            }
            "gtmonster" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .current_monster = HellevatorMonster::parse(&val.list());
            }
            "gtbonus" => {
                self.hellevator
                    .active
                    .get_or_insert_with(Default::default)
                    .daily_treat_bonus =
                    HellevatorTreatBonus::parse(&val.list());
            }
            "pendingrewards" => {
                self.mail.update_claimables(&val.list(), server_time);
            }
            "pendingrewardressources" => {
                self.mail
                    .open_claimable
                    .get_or_insert_with(Default::default)
                    .update_resources(&val.list());
            }
            "pendingreward" => {
                self.mail
                    .open_claimable
                    .get_or_insert_with(Default::default)
                    .update_items(&val.list());
            }
            "fightablegroups" => {
                self.guild
                    .get_or_insert_default()
                    .update_fightable_targets(&val.list())?;
            }
            "adventscalendar" => {
                self.specials.update_advent_calendar(&val.list());
            }
            "fortresschances" => {
                // chances for different gems to drop in the gem mine / 100
                // big/medium/small/orange/black/others
                // 3334/3333/3333/0/1700/8300
            }
            "deeds" => {
                self.deeds.update(&val.into_list("deeds")?);
            }
            "deedsandtitlesplayersave" => {
                // The deeds of glory of the player
                // {pid}/{glory}/{rank}/{bronze}/{silver}/{gold}/2/2/0/1/58/0/
                // 59/0/60/0/0/0/0/0/0/0
            }
            "deedshelves" => {
                // deedshelves (subkey => 1)
                // 1
            }
            "newdeeds" => {
                self.deeds.update_new(&val.into_list("newdeeds")?);
            }
            "titleinfos" => {
                // let data:Vec<_> = val.as_str().split('/').collect();
                // 1    // active title type?
                // 2    // hero titles?
                // 1644 // max rank?

                // Top 3?
                // for slice in data.skip(3, "titleinfos")?.chunks_exact(2) {
                // LordBurggraf/1761696040
                // scyth3/1761696052/
                // Deinnachbar/1761696060

                // }
            }
            "titleplayerinfos" => {

                // {pid}/2/2/0/{rank}/1761884016/482/10/0/217/1761821390/482
            }
            "fortressstorage" => {
                self.fortress
                    .get_or_insert_default()
                    .update_resources(&val.list(), server_time);
            }
            "fortressunits" => {
                self.fortress
                    .get_or_insert_default()
                    .update_units(&val.list(), server_time);
            }
            "fortress" => {
                self.fortress
                    .get_or_insert_default()
                    .update(&val.list(), server_time);
            }
            "wheel" => {
                self.specials.wheel.update(&val.list(), server_time);
            }
            "dice" => self.tavern.dice_game.update(&val.list(), server_time),
            "charactergroup" => {
                self.guild
                    .get_or_insert_with(Default::default)
                    .update_character_group(&val.list(), server_time);
            }
            "arena" => {
                self.arena.update(&val.list(), server_time);
            }
            "ownplayersavepotions" => {
                self.character.active_potions =
                    items::parse_active_potions(&val.list(), server_time);
            }
            "arcanetoilet" => {
                let data = val.list();
                // Toilet remains none as long as its level is 0
                let toilet_lvl = data.i64_or(0, 0);
                if toilet_lvl > 0 {
                    self.tavern
                        .toilet
                        .get_or_insert_with(Default::default)
                        .update(&data, server_time)?;
                } else {
                    data.ignore_all("inactive toilet");
                }
            }
            "vipstatus" => {
                other_player.get_or_insert_default().is_vip =
                    val.as_str() != "0";
            }
            "characterstatus" => {
                self.update_character_status(&val.list(), server_time);
            }
            "ownplayersavecharacter" => {
                self.update_character_save(&val.list(), server_time);
            }
            "adventure" => self.tavern.update_quests(&val.list()),
            "events" => {
                self.specials.events.update(&val.list(), server_time);
            }
            "tavernspecialend" | "tavernspecialsub" | "tavernspecial" => {
                val.list().ignore_all("removed old way to serve events");
            }
            "receiptlist"
            | "subscriptionstatus"
            | "subscriptionexpiredlist" => {}
            // Legendary Dungeons
            "iadungeonchances" => {
                // IDK
                val.list().ignore_all("drop chances are not modelled");
            }
            "iadungeontime" => {
                self.legendary_dungeon.update_time(&val.list(), server_time);
            }
            "iadungeonstatstotal" => {
                let dungeons =
                    self.legendary_dungeon.active.get_or_insert_default();
                dungeons.total_stats = TotalStats::parse(&val.list());
            }
            "iadungeonstats" => {
                let dungeons =
                    self.legendary_dungeon.active.get_or_insert_default();
                dungeons.stats = Stats::parse(&val.list());
            }
            "iadungeon" => {
                let dungeons =
                    self.legendary_dungeon.active.get_or_insert_default();
                dungeons.update(&val.list());
                if !all_values.contains_key("iapendingitems") {
                    dungeons.pending_items.clear();
                }
            }
            "iapendingitems" => {
                self.legendary_dungeon
                    .active
                    .get_or_insert_default()
                    .update_pending_items(&val.list());
            }
            "ialootitem" => {
                // The stuff, that was looted after a fight
                val.list().ignore_all("loot is already handled elsewhere");
            }
            "iamerchant" => {
                self.legendary_dungeon
                    .active
                    .get_or_insert_default()
                    .update_merchant(&val.list());
            }
            "iadungeon20cost" => {
                let data = val.list();
                self.legendary_dungeon
                    .active
                    .get_or_insert_default()
                    .heal_quarter_cost = data.u32_or(0, 0);
                data.ignore(1..data.len(), "extra healing cost values");
            }
            "iadungeonsoulstones" => {
                self.legendary_dungeon
                    .active
                    .get_or_insert_default()
                    .update_soul_stones(&val.list());
            }
            "iamap" => {
                // 25/-5159/1/-315/
                // 25/-5160/1/-315/
                // 25/-5172/1/-315/
                // 25/-5168/1/-315

                // Parsing this sucks. The first value is amount of levels
                // and the 2. is monster_id, so far so good. The next 2
                // values are weird though. If you change -315 to 315, it
                // counts as having visited the shop one, but I have no
                // idea how to further improve that. In addition, you can
                // inc. 1 in steps of 4 to inc. max shops by one... but
                // that breaks the total count of floors?? It is also
                // unclear how effect & name can be changed, might be
                // dependant on `LegendaryDungeonsEventTheme`? Whatever is
                // may be, I don't think we really need this, as long as
                // it does not contain the gems
                val.list().ignore_all("map layout is not needed for gems");
            }
            "otherplayerfortressinfo" => {
                other_player
                    .get_or_insert_default()
                    .update_fortress(&val.list());
            }
            x if x.contains("average") && x.ends_with("level") => {
                // We do not care about avg. item lvl
            }
            // This is the extra bonus effect all treats get that day
            x if x.contains("dungeonenemies") => {
                val.list().ignore_all("extra treat bonus is not needed");
            }
            x if x.starts_with("attbonus") => {
                // This is always 0s, so I have no idea what this could be
            }
            x if x.starts_with("fightequipment") => {
                // Equipment data for each fighter in multi-fight responses.
                // Format: item_count / 19-value items (different encoding
                // from regular Item — first value is model_id, not type)
            }
            x if x.starts_with("externaltoolequipment") => {
                // External tool/mount equipment data. Format unknown.
            }
            x if x.starts_with("fightdecoration") => {
                // Cosmetic decoration data. Not currently parsed.
            }
            x => {
                warn!("Update ignored {x} -> {val:?}");
            }
        }
        Ok(())
    }
}

/// Gets the number if the fight header, so for `fight4` it would return 4 and
/// for fight it would return 1
fn fight_no_from_header(header_name: &str) -> usize {
    let number_str =
        header_name.trim_start_matches(|a: char| !a.is_ascii_digit());
    let id: usize = number_str.parse().unwrap_or(1);
    id.max(1)
}

/// Stores the time difference between the server and the client to parse the
/// response timestamps and to always be able to know the servers (timezoned)
/// time without sending new requests to ask it
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ServerTime(i64);

impl ServerTime {
    /// Converts the raw timestamp from the server to the local time.
    #[must_use]
    pub(crate) fn convert_to_local(
        self,
        timestamp: i64,
        name: &str,
    ) -> Option<DateTime<Local>> {
        if matches!(timestamp, 0 | -1 | 1 | 11) {
            // For some reason these can be bad
            return None;
        }

        if !(1_000_000_000..=3_000_000_000).contains(&timestamp) {
            warn!("Weird time stamp: {timestamp} for {name}");
            return None;
        }
        DateTime::from_timestamp(timestamp - self.0, 0)?
            .naive_utc()
            .and_local_timezone(Local)
            .latest()
    }

    /// The current time of the server in their time zone (whatever that might
    /// be). This uses the system time and calculates the offset to the
    /// servers time, so this is NOT the time at the last request, but the
    /// actual current time of the server.
    #[must_use]
    pub fn current(&self) -> NaiveDateTime {
        Local::now().naive_local() + Duration::seconds(self.0)
    }

    #[must_use]
    /// Returns the duration remaining until the next midnight on the server.
    pub fn next_midnight(&self) -> std::time::Duration {
        let current = self.current();
        let tomorrow = current.date() + Duration::days(1);
        let tomorrow = NaiveDateTime::from(tomorrow);
        let sec_until_midnight =
            (tomorrow - current).to_std().unwrap_or_default().as_secs();
        // Time stuff is weird so make sure this never skips a day + actual
        // amount
        std::time::Duration::from_secs(sec_until_midnight % (60 * 60 * 24))
    }
}

// https://stackoverflow.com/a/59955929
trait StringSetExt {
    fn set(&mut self, s: &str);
}

impl StringSetExt for String {
    /// Replace the contents of a string with a string slice. This is basically
    /// `self = s.to_string()`, but without the deallication of self +
    /// allocation of s for that
    fn set(&mut self, s: &str) {
        self.replace_range(.., s);
    }
}

/// The cost of something
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NormalCost {
    /// The amount of silver something costs
    pub silver: u64,
    /// The amount of mushrooms something costs
    pub mushrooms: u16,
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        clippy::needless_range_loop
    )]

    use super::*;

    fn character_save_values() -> Vec<String> {
        let mut values = vec!["0".to_owned(); 70];
        values[0] = "ignored".to_owned();
        values[1] = "123456".to_owned();
        values[2] = "ignored".to_owned();
        values[3] = "1048618".to_owned();
        values[4] = "9000000000".to_owned();
        values[5] = "12345678".to_owned();
        values[6] = "4321".to_owned();
        values[7] = "17".to_owned();
        values[8] = "4".to_owned();
        values[9] = "206".to_owned();
        values[10] = "103".to_owned();
        values[11] = "2".to_owned();
        values[12] = "104".to_owned();
        values[13] = "5".to_owned();
        values[14] = "6".to_owned();
        values[15] = "7".to_owned();
        values[16] = "108".to_owned();
        values[17] = "9".to_owned();
        values[18] = "3".to_owned();
        values[19] = "1".to_owned();
        values[20] = "4".to_owned();
        values[21] = "260".to_owned();
        values[22] = "ignored".to_owned();
        values[23] = "98765".to_owned();
        values[24] = "123".to_owned();
        values[25] = "456".to_owned();
        values[26] = "12".to_owned();
        values[27] = "ignored".to_owned();
        values[28] = "345".to_owned();
        values[29] = "1700000029".to_owned();
        for idx in 30..45 {
            values[idx] = (idx - 29).to_string();
        }
        values[45..].fill("ignored".to_owned());
        values
    }

    fn character_status_values() -> Vec<String> {
        let mut values = vec!["0".to_owned(); 33];
        values[0] = "ignored".to_owned();
        values[1] = "1".to_owned();
        values[2] = "8".to_owned();
        values[3] = "1700000003".to_owned();
        values[4] = "ignored".to_owned();
        values[5] = "12".to_owned();
        values[6] = "345".to_owned();
        values[7] = "4".to_owned();
        values[8] = "17".to_owned();
        values[9] = "1700000009".to_owned();
        values[10..20].fill("ignored".to_owned());
        values[20] = "1700000020".to_owned();
        values[21] = "1700000021".to_owned();
        values[22] = "1700000022".to_owned();
        values[23..].fill("ignored".to_owned());
        values
    }

    #[test]
    fn updates_the_whole_tower_response() {
        use crate::gamestate::underworld::{
            UnderworldBuildingType, UnderworldResourceType, UnderworldUnitType,
        };

        let raw =
            "100001/0/100/360/1/0/0/4147/2539/2422/3743/2900/7153/2622/2391/\
             6428/4079/0/0/0/0/0/17534/481/951/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/416/5/56614/600/10/360/2/0/0/2422/2539/4147/\
             3743/2900/508/558/9704/5366/2203/0/0/0/0/0/4235/1244/2734/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/358/4/51450/600/2/\
             360/3/0/0/2422/4147/2539/3743/2900/1003/8878/910/7251/4199/0/0/0/\
             0/0/7117/582/1154/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/0/\
             0/0/368/1/106984/600/0/0/15/15/29/15/15/15/15/15/15/15/0/1188000/\
             1188000/162518400/0/49500/1439888618/1460585058/25182501/\
             1786541817/0/0/0/504/0/2000/2000/80";
        let data = Vals::from(raw);
        assert_eq!(data.len(), underworld::TOWER_RESPONSE_LEN);

        let mut state = GameState::default();
        state.update_tower(&data, ServerTime::default());
        data.assert_all_read();

        let companions = state.dungeons.companions.as_ref().unwrap();
        assert_eq!(companions[CompanionClass::Warrior].level, 360);
        assert_eq!(
            companions[CompanionClass::Warrior].attributes
                [AttributeType::Strength],
            4147
        );
        let uw = state.underworld.as_ref().unwrap();
        assert_eq!(
            uw.buildings[UnderworldBuildingType::HeartOfDarkness].level,
            15
        );
        assert_eq!(uw.buildings[UnderworldBuildingType::GoldPit].level, 29);
        assert_eq!(uw.units[UnderworldUnitType::Goblin].upgraded_amount, 416);
        assert_eq!(uw.units[UnderworldUnitType::Goblin].count, 5);
        assert_eq!(uw.souls_limit, 162_518_400);
        assert_eq!(
            uw.production[UnderworldResourceType::Souls].per_hour,
            49_500
        );
        assert_eq!(uw.lure_level, 504);
    }

    #[test]
    fn truncated_companion_equipment_uses_empty_defaults() {
        let raw = ["0"; EQUIPMENT_PARSE_LEN].join("/");
        let response = Response::parse(
            format!("companionequipment:{raw}"),
            NaiveDateTime::default(),
        )
        .unwrap();
        assert!(GameState::default().update(response).is_ok());
    }

    #[test]
    fn two_companion_equipment_blocks_keep_legacy_behavior() {
        let raw = ["0"; EQUIPMENT_PARSE_LEN * 2].join("/");
        let response = Response::parse(
            format!("companionequipment:{raw}"),
            NaiveDateTime::default(),
        )
        .unwrap();
        assert!(GameState::default().update(response).is_ok());
    }

    #[test]
    fn updates_the_whole_character_save_response() {
        let server_time = ServerTime(3_600);
        let raw = character_save_values().join("/");
        let data = Vals::from(raw.as_str());
        assert_eq!(data.len(), 70);

        let mut state = GameState::default();
        state.update_character_save(&data, server_time);
        data.assert_all_read();

        assert_eq!(state.character.player_id, 123_456);
        assert_eq!(state.character.level, 42);
        assert_eq!(state.character.experience, 9_000_000_000);
        assert_eq!(state.character.next_level_xp, 12_345_678);
        assert_eq!(state.character.honor, 4_321);
        assert_eq!(state.character.rank, 17);
        assert_eq!(state.character.race, Race::Dwarf);
        assert_eq!(state.character.class, Class::Assassin);
        assert_eq!(state.character.mount, Some(Mount::Dragon));
        assert_eq!(state.character.armor, 98_765);
        assert_eq!(state.character.min_damage, 123);
        assert_eq!(state.character.max_damage, 456);
        let expected_mount_end = server_time
            .convert_to_local(1_700_000_029, "mount end")
            .unwrap();
        assert_eq!(
            state.character.mount_end.as_ref(),
            Some(&expected_mount_end)
        );
        assert_eq!(
            state.character.portrait,
            Portrait {
                gender: Gender::Male,
                hair_color: 2,
                hair: 6,
                mouth: 4,
                brows: 3,
                eyes: 2,
                beards: 4,
                nose: 5,
                ears: 6,
                extra: 7,
                horns: 8,
                special_portrait: 9,
            }
        );
        assert_eq!(
            state.character.attribute_basis,
            EnumMap::from_array([1, 2, 3, 4, 5])
        );
        assert_eq!(
            state.character.attribute_additions,
            EnumMap::from_array([6, 7, 8, 9, 10])
        );
        assert_eq!(
            state.character.attribute_times_bought,
            EnumMap::from_array([11, 12, 13, 14, 15])
        );
        assert_eq!(state.guild.as_ref().unwrap().portal.damage_bonus, 12);
        assert_eq!(
            state.dungeons.portal.as_ref().unwrap().player_hp_bonus,
            345
        );
    }

    #[test]
    fn malformed_character_save_values_use_independent_defaults() {
        let server_time = ServerTime(3_600);
        let mut values = character_save_values();
        let raw = values.join("/");
        let data = Vals::from(raw.as_str());
        let mut state = GameState::default();
        state.update_character_save(&data, server_time);
        data.assert_all_read();

        for pos in [
            1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
            21, 23, 24, 25, 26,
        ] {
            values[pos] = "malformed".to_owned();
        }
        values[30..45].fill("malformed".to_owned());
        values[44] = "55".to_owned();

        let raw = values.join("/");
        let data = Vals::from(raw.as_str());
        state.update_character_save(&data, server_time);
        data.assert_all_read();

        assert_eq!(state.character.player_id, 0);
        assert_eq!(state.character.level, 0);
        assert_eq!(state.character.experience, 0);
        assert_eq!(state.character.next_level_xp, 0);
        assert_eq!(state.character.honor, 0);
        assert_eq!(state.character.rank, 0);
        assert_eq!(state.character.race, Race::Human);
        assert_eq!(state.character.class, Class::Warrior);
        assert_eq!(state.character.mount, None);
        assert_eq!(state.character.armor, 0);
        assert_eq!(state.character.min_damage, 0);
        assert_eq!(state.character.max_damage, 0);
        let expected_mount_end = server_time
            .convert_to_local(1_700_000_029, "mount end")
            .unwrap();
        assert_eq!(
            state.character.mount_end.as_ref(),
            Some(&expected_mount_end)
        );
        assert_eq!(
            state.character.portrait,
            Portrait {
                gender: Gender::Female,
                hair_color: 1,
                hair: 0,
                mouth: 1,
                brows: 1,
                eyes: 1,
                beards: 1,
                nose: 1,
                ears: 1,
                extra: 1,
                horns: 1,
                special_portrait: 0,
            }
        );
        assert_eq!(
            state.character.attribute_basis,
            EnumMap::from_array([0; 5])
        );
        assert_eq!(
            state.character.attribute_additions,
            EnumMap::from_array([0; 5])
        );
        assert_eq!(
            state.character.attribute_times_bought,
            EnumMap::from_array([0, 0, 0, 0, 55])
        );
        assert_eq!(state.guild.as_ref().unwrap().portal.damage_bonus, 0);
        assert_eq!(
            state.dungeons.portal.as_ref().unwrap().player_hp_bonus,
            345
        );
    }

    #[test]
    fn updates_the_whole_character_status_response() {
        let server_time = ServerTime(3_600);
        let raw = character_status_values().join("/");
        let data = Vals::from(raw.as_str());
        assert_eq!(data.len(), 33);

        let mut state = GameState::default();
        state.update_character_status(&data, server_time);
        data.assert_all_read();

        let expected_action_end = server_time
            .convert_to_local(1_700_000_003, "current action time")
            .unwrap();
        match state.tavern.current_action {
            CurrentAction::CityGuard { hours, busy_until } => {
                assert_eq!(hours, 8);
                assert_eq!(busy_until, expected_action_end);
            }
            action => panic!("unexpected current action: {action:?}"),
        }
        assert_eq!(state.tavern.beer_max, 12);
        assert_eq!(state.tavern.thirst_for_adventure_sec, 345);
        assert_eq!(state.tavern.beer_drunk, 4);
        assert_eq!(state.specials.calendar.collected, 17);
        let expected_calendar_next = server_time
            .convert_to_local(1_700_000_009, "calendar next")
            .unwrap();
        assert_eq!(
            state.specials.calendar.next_possible.as_ref(),
            Some(&expected_calendar_next)
        );
        let expected_pet_next = server_time
            .convert_to_local(1_700_000_020, "pet next free exploration")
            .unwrap();
        assert_eq!(
            state.pets.as_ref().unwrap().next_free_exploration.as_ref(),
            Some(&expected_pet_next)
        );
        let expected_dungeon_next = server_time
            .convert_to_local(1_700_000_021, "dungeon next free fight")
            .unwrap();
        assert_eq!(
            state.dungeons.next_free_fight.as_ref(),
            Some(&expected_dungeon_next)
        );
        let expected_healing_start = server_time
            .convert_to_local(1_700_000_022, "healing start")
            .unwrap();
        assert_eq!(
            state
                .legendary_dungeon
                .active
                .as_ref()
                .unwrap()
                .healing_start
                .as_ref(),
            Some(&expected_healing_start)
        );
    }

    #[test]
    fn zero_character_status_healing_time_clears_only_existing_state() {
        let server_time = ServerTime(3_600);
        let mut values = character_status_values();
        values[22] = "0".to_owned();
        let raw = values.join("/");
        let old_start = server_time
            .convert_to_local(1_700_000_100, "test healing start")
            .unwrap();

        let data = Vals::from(raw.as_str());
        let mut cached_state = GameState::default();
        cached_state.legendary_dungeon.active =
            Some(LegendaryDungeon::default());
        cached_state
            .legendary_dungeon
            .active
            .as_mut()
            .unwrap()
            .healing_start = Some(old_start);
        cached_state.update_character_status(&data, server_time);
        data.assert_all_read();
        assert!(
            cached_state
                .legendary_dungeon
                .active
                .as_ref()
                .unwrap()
                .healing_start
                .is_none()
        );

        let data = Vals::from(raw.as_str());
        let mut empty_state = GameState::default();
        empty_state.update_character_status(&data, server_time);
        data.assert_all_read();
        assert!(empty_state.legendary_dungeon.active.is_none());
    }

    #[test]
    fn truncated_malformed_character_status_uses_defaults() {
        let server_time = ServerTime(3_600);
        let raw = "ignored/malformed/malformed/malformed/ignored/malformed/\
                   malformed/malformed/malformed/malformed";
        let data = Vals::from(raw);
        let old_time = server_time
            .convert_to_local(1_700_000_100, "test status time")
            .unwrap();
        let mut state = GameState::default();
        state.tavern.current_action = CurrentAction::CityGuard {
            hours: 9,
            busy_until: old_time,
        };
        state.tavern.beer_max = 9;
        state.tavern.thirst_for_adventure_sec = 9;
        state.tavern.beer_drunk = 9;
        state.specials.calendar.collected = 9;
        state.specials.calendar.next_possible = Some(old_time);
        state.pets = Some(Pets {
            next_free_exploration: Some(old_time),
            ..Default::default()
        });
        state.dungeons.next_free_fight = Some(old_time);
        state.legendary_dungeon.active = Some(LegendaryDungeon::default());
        state
            .legendary_dungeon
            .active
            .as_mut()
            .unwrap()
            .healing_start = Some(old_time);

        state.update_character_status(&data, server_time);
        data.assert_all_read();

        assert_eq!(state.tavern.current_action, CurrentAction::Idle);
        assert_eq!(state.tavern.beer_max, 0);
        assert_eq!(state.tavern.thirst_for_adventure_sec, 0);
        assert_eq!(state.tavern.beer_drunk, 0);
        assert_eq!(state.specials.calendar.collected, 245);
        assert!(state.specials.calendar.next_possible.is_none());
        assert!(state.pets.as_ref().unwrap().next_free_exploration.is_none());
        assert!(state.dungeons.next_free_fight.is_none());
        assert!(
            state
                .legendary_dungeon
                .active
                .as_ref()
                .unwrap()
                .healing_start
                .is_none()
        );
    }

    #[test]
    fn portrait_tolerates_invalid_values_and_ignores_extras() {
        let data = Vals::from(
            "256/9223372036854775807/-1/-1/-1/-1/-1/-1/-1/99/-1/-1/extra",
        );
        let portrait = Portrait::parse_vals(&data);
        data.assert_all_read();

        assert_eq!(
            portrait,
            Portrait {
                gender: Gender::Female,
                hair_color: 100,
                hair: 7,
                mouth: 1,
                brows: 1,
                eyes: 1,
                beards: 1,
                nose: 1,
                ears: 1,
                extra: 1,
                horns: 1,
                special_portrait: 99,
            }
        );
    }

    #[test]
    fn resources_update_reads_every_mapped_field_and_ignores_gaps() {
        let raw = "ignored/10/20/30/40/50/ignored/60/ignored/70/80/90/1/2/3/4/\
                   5/extra/more";
        let data = Vals::from(raw);
        let mut state = GameState::default();

        state.update_resources(&data);
        data.assert_all_read();

        assert_eq!(state.character.mushrooms, 10);
        assert_eq!(state.character.silver, 20);
        assert_eq!(state.specials.wheel.lucky_coins, 30);
        assert_eq!(state.tavern.quicksand_glasses, 40);
        let fortress = state.fortress.as_ref().unwrap();
        assert_eq!(
            fortress.resources.get(FortressResourceType::Wood).current,
            50
        );
        assert_eq!(
            fortress.resources.get(FortressResourceType::Stone).current,
            60
        );
        let bs = state.blacksmith.as_ref().unwrap();
        assert_eq!(bs.metal, 70);
        assert_eq!(bs.arcane, 80);
        assert_eq!(state.underworld.as_ref().unwrap().souls_current, 90);
        let pets = state.pets.as_ref().unwrap();
        for (idx, element) in HabitatType::iter().enumerate() {
            assert_eq!(
                pets.habitats.get(element).fruits,
                u16::try_from(idx).unwrap_or(0) + 1
            );
        }

        let truncated = Vals::from("ignored/7");
        let mut fresh = GameState::default();
        fresh.update_resources(&truncated);
        truncated.assert_all_read();
        assert_eq!(fresh.character.mushrooms, 7);
        assert_eq!(fresh.character.silver, 0);
        assert_eq!(fresh.underworld.as_ref().unwrap().souls_current, 0);
    }

    fn parse_update(body: &str) -> Response {
        Response::parse(body.to_string(), NaiveDateTime::default()).unwrap()
    }

    #[test]
    fn battle_reward_item_is_attached_to_the_last_fight() {
        let mut state = GameState::default();
        state
            .update(parse_update(
                "fightresult:1/0/-10/100/2/3/0/4/5/0/0/0/0/0/0/0/0/0/0/0/0/0/\
                 0&battlerewarditem:5/0/0/2001/0/11/0/5/0/0/3/0/0/122/0/0/0/2/\
                 0",
            ))
            .unwrap();

        let fight = state.last_fight.as_ref().unwrap();
        assert!(fight.has_player_won);
        assert_eq!(fight.xp_change, 100);
        let item = fight.item_won.as_ref().unwrap();
        assert_eq!(item.typ, ItemType::Gloves);
        assert_eq!(item.price, 122);
    }

    #[test]
    fn an_empty_battle_reward_keeps_the_fightresult_item() {
        let mut state = GameState::default();
        state
            .update(parse_update(
                "fightresult:1/0/-10/100/2/3/0/4/5/1/0/0/1010/0/149/265/5/4/0/\
                 108/72/0/83940/10/0/0/45/0&battlerewarditem:0/0/0/0/0/0/0/0/\
                 0/0/0/0/0/0/0/0/0/0/0",
            ))
            .unwrap();

        let fight = state.last_fight.as_ref().unwrap();
        assert_eq!(fight.item_won.as_ref().unwrap().price, 83_940);
    }

    #[test]
    fn a_battle_reward_without_a_fight_result_is_kept() {
        let mut state = GameState::default();
        state
            .update(parse_update(
                "battlerewarditem:5/0/0/2001/0/11/0/5/0/0/3/0/0/122/0/0/0/2/0",
            ))
            .unwrap();

        let item = state
            .last_fight
            .as_ref()
            .unwrap()
            .item_won
            .as_ref()
            .unwrap();
        assert_eq!(item.typ, ItemType::Gloves);
    }

    #[test]
    fn expedition_reward_items_and_reward_subevents_are_accepted() {
        let mut state = GameState::default();
        state
            .update(parse_update(
                "expeditionrewarditems:3/0/0/2001/0/6/0/5/0/0/2/0/0/67/0/0/0/\
                 1/0/&expeditionrewarditems:&rewardsubevents:74295",
            ))
            .unwrap();
    }

    #[test]
    fn hellevator_solo_ranking_updates_parse_without_errors() {
        let mut state = GameState::default();
        let raw = "gtrank:0/0&gtrankingsinglemax:243&gtbracketsinglelist:1/1/\
                   1/4/4/4/4/4/4/4/10/10/10/10/15/30/30/30/30/45/45/45/45/60/\
                   20000/&gtpreviewrewardsingle:1:17/0/1/";
        let response =
            Response::parse(raw.to_owned(), NaiveDateTime::default()).unwrap();
        state.update(response).unwrap();

        let hellevator = state.hellevator.active.as_ref().unwrap();
        assert_eq!(hellevator.guild_rank, 0);
        assert_eq!(hellevator.player_rank, 0);
        assert_eq!(state.hall_of_fames.hellevator_player_total, Some(243));
        assert_eq!(hellevator.player_rank_to_rewards_rank(1), Some(1));
        assert_eq!(hellevator.player_rank_to_rewards_rank(4), Some(4));

        let nonzero = Response::parse(
            "gtrank:12/34".to_owned(),
            NaiveDateTime::default(),
        )
        .unwrap();
        state.update(nonzero).unwrap();
        let hellevator = state.hellevator.active.as_ref().unwrap();
        assert_eq!(hellevator.guild_rank, 12);
        assert_eq!(hellevator.player_rank, 34);
    }
}
