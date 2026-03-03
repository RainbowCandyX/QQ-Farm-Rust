use crate::config::game_config::GameConfig;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct PlantAnalysis {
    pub seed_id: i64,
    pub name: String,
    pub level_need: i64,
    pub exp: i64,
    pub grow_secs: i64,
    pub fruit_count: i64,
    pub fruit_price: i64,
    pub seed_price: i64,
    pub exp_per_hour: f64,
    pub profit_per_hour: f64,
}

/// Analyze all plants and rank them by various criteria
pub fn analyze_plants(game_config: &GameConfig, sort_by: &str) -> Vec<PlantAnalysis> {
    let mut results = Vec::new();

    for plant in game_config.plants.values() {
        let grow_secs = GameConfig::total_grow_secs(&plant.grow_phases);
        if grow_secs <= 0 {
            continue;
        }

        let fruit_count = plant.fruit.as_ref().map(|f| f.count).unwrap_or(0);
        let fruit_id = plant.fruit.as_ref().map(|f| f.id).unwrap_or(0);
        let fruit_price = game_config.item_price(fruit_id);
        let seed_price = game_config.item_price(plant.seed_id);

        let sell_value = fruit_count * fruit_price;
        let profit = sell_value - seed_price;

        let exp_per_hour = plant.exp as f64 / grow_secs as f64 * 3600.0;
        let profit_per_hour = profit as f64 / grow_secs as f64 * 3600.0;

        results.push(PlantAnalysis {
            seed_id: plant.seed_id,
            name: plant.name.clone(),
            level_need: plant.land_level_need,
            exp: plant.exp,
            grow_secs,
            fruit_count,
            fruit_price,
            seed_price,
            exp_per_hour,
            profit_per_hour,
        });
    }

    match sort_by {
        "exp" => results.sort_by(|a, b| b.exp_per_hour.partial_cmp(&a.exp_per_hour).unwrap()),
        "profit" => {
            results.sort_by(|a, b| b.profit_per_hour.partial_cmp(&a.profit_per_hour).unwrap())
        }
        "level" => results.sort_by(|a, b| b.level_need.cmp(&a.level_need)),
        _ => results.sort_by(|a, b| b.exp_per_hour.partial_cmp(&a.exp_per_hour).unwrap()),
    }

    results
}
