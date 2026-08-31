use crate::{config::Config, state::State};
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn load(dir: &Path) -> Result<(Config, State), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let cfg = seed(dir, "config.toml", include_str!("../config/economy.toml"))?;
    let config: Config = toml::from_str(&fs::read_to_string(cfg).map_err(|e| e.to_string())?)
        .map_err(|e| format!("invalid config.toml: {e}"))?;
    config.validate()?;
    let path = dir.join("state.json");
    let backup = dir.join("state.json.bak");
    let state = if path.exists() {
        read(&path).or_else(|first| {
            if backup.exists() {
                read(&backup)
            } else {
                Err(first)
            }
        })?
    } else {
        State::default()
    };
    Ok((config, state))
}
fn seed(dir: &Path, name: &str, text: &str) -> Result<PathBuf, String> {
    let p = dir.join(name);
    if !p.exists() {
        fs::write(&p, text).map_err(|e| e.to_string())?;
    }
    Ok(p)
}
fn read(path: &Path) -> Result<State, String> {
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
pub fn save(dir: &Path, state: &State) -> Result<(), String> {
    let target = dir.join("state.json");
    let temp = dir.join("state.json.tmp");
    let backup = dir.join("state.json.bak");
    fs::write(
        &temp,
        serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if backup.exists() {
        fs::remove_file(&backup).map_err(|e| e.to_string())?;
    }
    if target.exists() {
        fs::rename(&target, &backup).map_err(|e| e.to_string())?;
    }
    if let Err(e) = fs::rename(&temp, &target) {
        if backup.exists() {
            let _ = fs::rename(&backup, &target);
        }
        return Err(e.to_string());
    }
    Ok(())
}
