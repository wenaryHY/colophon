use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BackupProvider {
    Local,
    S3,
}

impl BackupProvider {
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            BackupProvider::Local => "local",
            BackupProvider::S3 => "s3",
        }
    }
}

impl FromStr for BackupProvider {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "local" => Ok(Self::Local),
            "s3" => Ok(Self::S3),
            _ => Err("invalid backup provider"),
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BackupStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

impl BackupStatus {
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            BackupStatus::Pending => "pending",
            BackupStatus::Running => "running",
            BackupStatus::Completed => "completed",
            BackupStatus::Failed => "failed",
        }
    }
}

impl FromStr for BackupStatus {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pending" => Ok(Self::Pending),
            "running" => Ok(Self::Running),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            _ => Err("invalid backup status"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BackupScheduleFrequency {
    Hourly,
    Daily,
    Weekly,
    Monthly,
}

impl BackupScheduleFrequency {
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            BackupScheduleFrequency::Hourly => "hourly",
            BackupScheduleFrequency::Daily => "daily",
            BackupScheduleFrequency::Weekly => "weekly",
            BackupScheduleFrequency::Monthly => "monthly",
        }
    }

    #[must_use]
    pub fn cron_expression(&self, hour: u32, minute: u32) -> String {
        match self {
            BackupScheduleFrequency::Hourly => format!("0 {minute} * * * * *"),
            BackupScheduleFrequency::Daily => format!("0 {minute} {hour} * * * *"),
            BackupScheduleFrequency::Weekly => format!("0 {minute} {hour} * * 0 *"),
            BackupScheduleFrequency::Monthly => format!("0 {minute} {hour} 1 * * *"),
        }
    }
}

impl FromStr for BackupScheduleFrequency {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "hourly" => Ok(Self::Hourly),
            "daily" => Ok(Self::Daily),
            "weekly" => Ok(Self::Weekly),
            "monthly" => Ok(Self::Monthly),
            _ => Err("invalid backup schedule frequency"),
        }
    }
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Backup {
    pub id: String,
    pub created_at: String,
    pub size: i64,
    pub provider: String,
    pub status: String,
    pub manifest_hash: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct BackupSchedule {
    pub id: String,
    pub enabled: bool,
    pub frequency: String,
    pub hour: i32,
    pub minute: i32,
    pub provider: String,
    pub last_run_at: Option<String>,
    pub next_run_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy)]
pub enum RestoreStep {
    Validate,
    Extract,
    Merge,
    Replace,
    ClearCache,
}

impl RestoreStep {
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            RestoreStep::Validate => "validate",
            RestoreStep::Extract => "extract",
            RestoreStep::Merge => "merge",
            RestoreStep::Replace => "replace",
            RestoreStep::ClearCache => "clear_cache",
        }
    }
}
