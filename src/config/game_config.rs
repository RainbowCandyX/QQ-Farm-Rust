use anyhow::Result;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct PlantConfig {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub mutant: String,
    pub fruit: Option<FruitInfo>,
    pub seed_id: i64,
    pub land_level_need: i64,
    #[serde(default = "default_one")]
    pub seasons: i64,
    #[serde(default)]
    pub grow_phases: String,
    #[serde(default)]
    pub exp: i64,
    #[serde(default)]
    pub size: i64,
}

fn default_one() -> i64 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct FruitInfo {
    pub id: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct RoleLevelEntry {
    pub level: i64,
    pub exp: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct ItemInfoEntry {
    pub id: i64,
    #[serde(default)]
    pub r#type: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub interaction_type: String,
    #[serde(default)]
    pub price_id: i64,
    #[serde(default)]
    pub price: i64,
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub target_id: i64,
    #[serde(default)]
    pub asset_name: String,
    #[serde(default)]
    pub icon_res: String,
    #[serde(default)]
    pub can_use: i64,
    #[serde(default)]
    pub desc: String,
}

/// All game configuration data, loaded once at startup
#[derive(Debug, Clone)]
pub struct GameConfig {
    /// All plants indexed by plant ID
    pub plants: HashMap<i64, PlantConfig>,
    /// Seed ID -> Plant config lookup
    pub seed_to_plant: HashMap<i64, PlantConfig>,
    /// Fruit ID -> Plant config lookup
    pub fruit_to_plant: HashMap<i64, PlantConfig>,
    /// All items indexed by item ID
    pub items: HashMap<i64, ItemInfoEntry>,
    /// Level progression
    pub role_levels: Vec<RoleLevelEntry>,
}

impl GameConfig {
    pub fn load(data_dir: &Path) -> Result<Self> {
        let plants_json = std::fs::read_to_string(data_dir.join("Plant.json"))?;
        let plants_list: Vec<PlantConfig> = serde_json::from_str(&plants_json)?;

        let items_json = std::fs::read_to_string(data_dir.join("ItemInfo.json"))?;
        let items_list: Vec<ItemInfoEntry> = serde_json::from_str(&items_json)?;

        let levels_json = std::fs::read_to_string(data_dir.join("RoleLevel.json"))?;
        let role_levels: Vec<RoleLevelEntry> = serde_json::from_str(&levels_json)?;

        let mut plants = HashMap::new();
        let mut seed_to_plant = HashMap::new();
        let mut fruit_to_plant = HashMap::new();

        for plant in plants_list {
            seed_to_plant.insert(plant.seed_id, plant.clone());
            if let Some(ref fruit) = plant.fruit {
                fruit_to_plant.insert(fruit.id, plant.clone());
            }
            plants.insert(plant.id, plant);
        }

        let items: HashMap<i64, ItemInfoEntry> =
            items_list.into_iter().map(|i| (i.id, i)).collect();

        Ok(GameConfig {
            plants,
            seed_to_plant,
            fruit_to_plant,
            items,
            role_levels,
        })
    }

    /// Get item name by ID
    #[allow(dead_code)]
    pub fn item_name(&self, id: i64) -> &str {
        self.items
            .get(&id)
            .map(|i| i.name.as_str())
            .unwrap_or("未知物品")
    }

    /// Get item sell price by ID
    pub fn item_price(&self, id: i64) -> i64 {
        self.items.get(&id).map(|i| i.price).unwrap_or(0)
    }

    /// Get plant config by seed ID
    pub fn plant_by_seed(&self, seed_id: i64) -> Option<&PlantConfig> {
        self.seed_to_plant.get(&seed_id)
    }

    /// Get plant config by fruit ID
    #[allow(dead_code)]
    pub fn plant_by_fruit(&self, fruit_id: i64) -> Option<&PlantConfig> {
        self.fruit_to_plant.get(&fruit_id)
    }

    /// Parse grow_phases string like "种子:30;发芽:30;成熟:0;" into total grow seconds
    pub fn total_grow_secs(phases_str: &str) -> i64 {
        phases_str
            .split(';')
            .filter(|s| !s.is_empty())
            .filter_map(|s| {
                let parts: Vec<&str> = s.split(':').collect();
                if parts.len() == 2 {
                    parts[1].parse::<i64>().ok()
                } else {
                    None
                }
            })
            .sum()
    }

    /// Get level for a given exp amount
    #[allow(dead_code)]
    pub fn level_for_exp(&self, exp: i64) -> i64 {
        let mut level = 1;
        for entry in &self.role_levels {
            if exp >= entry.exp {
                level = entry.level;
            } else {
                break;
            }
        }
        level
    }
}
