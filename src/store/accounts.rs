use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub gid: i64,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub remarks: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountsData {
    #[serde(default)]
    pub accounts: Vec<Account>,
}

impl Default for AccountsData {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
        }
    }
}

pub struct AccountsManager {
    pub data: AccountsData,
    file_path: PathBuf,
}

impl AccountsManager {
    pub fn load(data_dir: &Path) -> Result<Self> {
        let file_path = data_dir.join("accounts.json");
        let data = if file_path.exists() {
            let content = std::fs::read_to_string(&file_path)?;
            serde_json::from_str(&content)?
        } else {
            AccountsData::default()
        };
        Ok(Self { data, file_path })
    }

    pub fn save(&self) -> Result<()> {
        let tmp_path = self.file_path.with_extension("json.tmp");
        let content = serde_json::to_string_pretty(&self.data)?;
        std::fs::write(&tmp_path, &content)?;
        std::fs::rename(&tmp_path, &self.file_path)?;
        Ok(())
    }

    pub fn get_account(&self, id: &str) -> Option<&Account> {
        self.data.accounts.iter().find(|a| a.id == id)
    }

    #[allow(dead_code)]
    pub fn get_account_mut(&mut self, id: &str) -> Option<&mut Account> {
        self.data.accounts.iter_mut().find(|a| a.id == id)
    }

    pub fn add_or_update(&mut self, account: Account) -> Result<()> {
        if let Some(existing) = self.data.accounts.iter_mut().find(|a| a.id == account.id) {
            *existing = account;
        } else {
            self.data.accounts.push(account);
        }
        self.save()
    }

    pub fn delete(&mut self, id: &str) -> Result<()> {
        self.data.accounts.retain(|a| a.id != id);
        self.save()
    }

    pub fn list_enabled(&self) -> Vec<&Account> {
        self.data.accounts.iter().filter(|a| a.enabled).collect()
    }
}
