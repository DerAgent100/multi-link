//! Befehle für die Oberfläche (Inventar-Manager).

use super::actions::{self, LoadoutItem, Step};
use super::inventory::{self, Inventory};
use super::store::{self, Loadout, TagInfo};
use super::{api, auth, d1, dim_import, farming, manifest, optimizer, progress, vendors, wishlist, DestinyState};
use crate::state::AppState;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;

fn ds(state: &AppState) -> Arc<DestinyState> {
    state.destiny.clone()
}

// ---------- Anmeldung ----------

#[derive(Serialize)]
pub struct Status {
    auth: auth::AuthStatus,
    manifest_d2: bool,
    manifest_d1: bool,
    redirect: &'static str,
}

#[tauri::command]
pub fn destiny_status(state: State<AppState>) -> Status {
    let d = ds(&state);
    Status {
        auth: auth::status(&state.settings().bungie_client_id),
        manifest_d2: d.manifest(false).is_some(),
        manifest_d1: d.manifest(true).is_some(),
        redirect: auth::REDIRECT_PAGE,
    }
}

#[tauri::command]
pub fn destiny_login(app: AppHandle, state: State<AppState>) -> Res<()> {
    let s = state.settings();
    let client_id = api::client_id(&s.bungie_client_id).ok_or("NO_CLIENT_ID")?;
    if api::api_key().is_none() {
        return Err("NO_API_KEY".into());
    }
    let st = auth::new_state();
    *state.destiny.pending_state.lock().unwrap() = Some(st.clone());
    app.opener().open_url(auth::authorize_url(&client_id, &st), None::<&str>).map_err(|e| e.to_string())
}

/// Abschluss per Rücksprung-Link oder manuell eingefügtem Code
pub async fn finish_login(app: &AppHandle, code: &str, state_param: Option<&str>) -> Res<()> {
    let st = app.state::<AppState>();
    let client_id = api::client_id(&st.settings().bungie_client_id).ok_or("NO_CLIENT_ID")?;
    let d = st.destiny.clone();
    let result = auth::complete(&st.http, &d, &client_id, code, state_param).await;
    let _ = app.emit("destiny-auth", json!({"ok": result.is_ok(), "error": result.as_ref().err()}));
    result
}

#[tauri::command]
pub async fn destiny_login_code(app: AppHandle, code: String) -> Res<()> {
    // Auch komplette Rücksprung-Adressen werden akzeptiert
    let (code, state) = auth::parse_callback(&code)
        .or_else(|| url::Url::parse(&format!("multilink://auth?{}", code.split('?').next_back().unwrap_or(""))).ok().and_then(|u| auth::parse_callback(u.as_str())))
        .unwrap_or((code.trim().to_string(), None));
    finish_login(&app, &code, state.as_deref()).await
}

#[tauri::command]
pub fn destiny_logout(state: State<AppState>) {
    auth::logout();
    let d = ds(&state);
    *d.inventory.write().unwrap() = None;
    *d.inventory_d1.write().unwrap() = None;
    *d.memberships.write().unwrap() = None;
    *d.last_profile.write().unwrap() = None;
}

// ---------- Inventar ----------

async fn memberships(state: &AppState) -> Res<Value> {
    let d = ds(state);
    if let Some(m) = d.memberships.read().unwrap().clone() {
        return Ok(m);
    }
    let m = api::get(&state.http, &d, "/User/GetMembershipsForCurrentUser/", true).await?;
    *d.memberships.write().unwrap() = Some(m.clone());
    Ok(m)
}

/// Lädt das Inventar frisch von Bungie und speichert es im Zustand.
pub async fn refresh(app: &AppHandle, version: u8) -> Res<Inventory> {
    let state = app.state::<AppState>();
    let d = ds(&state);
    let lang = state.settings().language;
    let d1 = version == 1;
    let m = manifest::ensure(app, &state.http, &d, &lang, d1).await?;
    let mem = memberships(&state).await?;
    let inv = if d1 {
        d1::load(&state.http, &d, &mem, &m).await?
    } else {
        let (mt, mid) = inventory::pick_membership(&mem).ok_or("Kein Destiny-2-Konto gefunden.")?;
        let r = api::get(&state.http, &d, &format!("/Destiny2/{mt}/Profile/{mid}/?components={}", inventory::PROFILE_COMPONENTS), true).await?;
        let inv = {
            let wish = d.wishlist.read().unwrap();
            inventory::parse(&r, &m, &wish, mt, &mid)
        };
        // Nur die für „Fortschritt“ nötigen Teile behalten – nicht die komplette (große) Antwort
        let slim = json!({"profile": r["profile"], "characterProgressions": r["characterProgressions"]});
        drop(r);
        *d.last_profile.write().unwrap() = Some(slim);
        inv
    };
    if d1 {
        *d.inventory_d1.write().unwrap() = Some(inv.clone());
    } else {
        *d.inventory.write().unwrap() = Some(inv.clone());
    }
    let _ = app.emit("destiny-inventory", json!({"version": version, "fetched_at": inv.fetched_at}));
    Ok(inv)
}

fn cached(state: &AppState, version: u8) -> Option<Inventory> {
    let d = ds(state);
    if version == 1 { d.inventory_d1.read().unwrap().clone() } else { d.inventory.read().unwrap().clone() }
}

#[tauri::command]
pub async fn destiny_inventory(app: AppHandle, state: State<'_, AppState>, version: u8, force: bool) -> Res<Inventory> {
    if !force {
        if let Some(inv) = cached(&state, version) {
            if crate::db::now() - inv.fetched_at < 30 {
                return Ok(inv);
            }
        }
    }
    refresh(&app, version).await
}

#[tauri::command]
pub fn destiny_tags(state: State<AppState>) -> HashMap<String, TagInfo> {
    state.with_db(store::tags_all)
}

#[tauri::command]
pub fn destiny_set_tag(state: State<AppState>, item_id: String, info: TagInfo) -> Res<()> {
    state.with_db(|c| store::tag_set(c, &item_id, &info)).map_err(|e| e.to_string())
}

/// Führt einen Plan aus und lädt danach das Inventar neu.
async fn run_steps(app: &AppHandle, inv: &Inventory, steps: Vec<Step>) -> Res<Inventory> {
    let state = app.state::<AppState>();
    let d = ds(&state);
    let _ = app.emit("destiny-busy", json!({"steps": steps.len()}));
    let result = actions::execute(&state.http, &d, inv, &steps).await;
    let fresh = refresh(app, inv.version).await;
    let _ = app.emit("destiny-busy", json!({"steps": 0}));
    result?;
    fresh
}

#[tauri::command]
pub async fn destiny_move(app: AppHandle, state: State<'_, AppState>, version: u8, item_id: String, target: String, equip: bool) -> Res<Inventory> {
    let inv = cached(&state, version).ok_or("Inventar noch nicht geladen.")?;
    let mut sim = inv.clone();
    let mut steps = vec![];
    actions::plan_move(&mut sim, &mut steps, &item_id, &target, equip, &HashSet::new())?;
    if steps.is_empty() {
        return Ok(inv);
    }
    run_steps(&app, &inv, steps).await
}

#[tauri::command]
pub async fn destiny_lock(app: AppHandle, state: State<'_, AppState>, item_id: String, locked: bool) -> Res<Inventory> {
    let inv = cached(&state, 2).ok_or("Inventar noch nicht geladen.")?;
    let it = inv.item(&item_id).ok_or("Item nicht gefunden.")?;
    let character = if it.owner == "vault" { inv.characters.first().map(|c| c.id.clone()).unwrap_or_default() } else { it.owner.clone() };
    let d = ds(&state);
    api::action(&state.http, &d, "/Destiny2/Actions/Items/SetLockState/", json!({"state": locked, "itemId": item_id, "characterId": character, "membershipType": inv.membership_type})).await?;
    refresh(&app, 2).await
}

fn protected_ids(state: &AppState) -> HashSet<String> {
    state.with_db(store::tags_all).into_iter().filter(|(_, t)| t.tag == "favorite" || t.tag == "keep").map(|(k, _)| k).collect()
}

/// Alle nicht ausgerüsteten, nicht gesperrten und nicht markierten Waffen/Rüstungen
/// des aktuellen Charakters in den Tresor.
#[tauri::command]
pub async fn destiny_vault_unneeded(app: AppHandle, state: State<'_, AppState>) -> Res<Inventory> {
    let inv = cached(&state, 2).ok_or("Inventar noch nicht geladen.")?;
    let steps = farming::plan_with(&inv, &protected_ids(&state), 2, 1);
    if steps.is_empty() {
        return Ok(inv);
    }
    run_steps(&app, &inv, steps).await
}

/// Holt alle Items des aktuellen Charakters aus dem Postmeister.
#[tauri::command]
pub async fn destiny_pull_postmaster(app: AppHandle, state: State<'_, AppState>) -> Res<Inventory> {
    let inv = cached(&state, 2).ok_or("Inventar noch nicht geladen.")?;
    let ch = inv.characters.first().map(|c| c.id.clone()).ok_or("Kein Charakter.")?;
    let mut sim = inv.clone();
    let mut steps = vec![];
    let ids: Vec<String> = inv.items.iter().filter(|i| i.owner == ch && i.postmaster).map(|i| i.id.clone()).collect();
    for id in ids {
        // Fehler einzelner Items (z. B. kein Platz) überspringen
        let mut s = vec![];
        let mut trial = sim.clone();
        if actions::plan_move(&mut trial, &mut s, &id, &ch, false, &HashSet::new()).is_ok() {
            sim = trial;
            steps.extend(s);
        }
    }
    if steps.is_empty() {
        return Ok(inv);
    }
    run_steps(&app, &inv, steps).await
}

// ---------- Loadouts ----------

#[tauri::command]
pub fn destiny_loadouts(state: State<AppState>, version: u8) -> Vec<Loadout> {
    state.with_db(|c| store::loadouts_all(c, version))
}

#[tauri::command]
pub fn destiny_save_loadout(state: State<AppState>, loadout: Loadout) -> Res<i64> {
    if loadout.name.trim().is_empty() {
        return Err("Name fehlt.".into());
    }
    state.with_db(|c| store::loadout_save(c, &loadout)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn destiny_delete_loadout(state: State<AppState>, id: i64) -> Res<()> {
    state.with_db(|c| store::loadout_delete(c, id)).map_err(|e| e.to_string())
}

/// Speichert die aktuelle Ausrüstung eines Charakters als Loadout.
#[tauri::command]
pub fn destiny_loadout_from_equipped(state: State<AppState>, version: u8, character: String, name: String) -> Res<i64> {
    let inv = cached(&state, version).ok_or("Inventar noch nicht geladen.")?;
    let ch = inv.characters.iter().find(|c| c.id == character).ok_or("Charakter nicht gefunden.")?;
    let items: Vec<LoadoutItem> = inv
        .items
        .iter()
        .filter(|i| i.owner == character && i.equipped && (i.item_type == 2 || i.item_type == 3 || i.item_type == 16))
        .map(|i| LoadoutItem { id: i.id.clone(), hash: i.hash, equip: true })
        .collect();
    let l = Loadout { version, name, class_type: ch.class_type, items, ..Default::default() };
    state.with_db(|c| store::loadout_save(c, &l)).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn destiny_apply_loadout(app: AppHandle, state: State<'_, AppState>, id: i64, character: String) -> Res<Inventory> {
    let loadout = state
        .with_db(|c| store::loadouts_all(c, 2).into_iter().chain(store::loadouts_all(c, 1)))
        .find(|l| l.id == id)
        .ok_or("Loadout nicht gefunden.")?;
    let inv = cached(&state, loadout.version).ok_or("Inventar noch nicht geladen.")?;
    let mut sim = inv.clone();
    let steps = actions::plan_loadout(&mut sim, &loadout.items, &character)?;
    run_steps(&app, &inv, steps).await
}

#[derive(Serialize)]
pub struct ImportResult {
    tags: usize,
    loadouts: usize,
}

#[tauri::command]
pub fn destiny_import_dim(state: State<AppState>, text: String) -> Res<ImportResult> {
    let data = dim_import::parse(&text)?;
    state.with_db(|c| {
        for (id, info) in &data.tags {
            store::tag_set(c, id, info).ok();
        }
        for l in &data.loadouts {
            store::loadout_save(c, l).ok();
        }
    });
    Ok(ImportResult { tags: data.tags.len(), loadouts: data.loadouts.len() })
}

// ---------- Wunschlisten ----------

pub async fn load_wishlists(app: &AppHandle) -> Res<usize> {
    let state = app.state::<AppState>();
    let urls = state.settings().wishlist_urls;
    let mut w = wishlist::Wishlist::default();
    for u in urls.iter().filter(|u| u.starts_with("https://")) {
        if let Ok(r) = state.http.get(u).send().await {
            if let Ok(t) = r.text().await {
                w.parse_into(&t);
            }
        }
    }
    let n = w.rolls.values().map(|v| v.len()).sum::<usize>() + w.any.len();
    *state.destiny.wishlist.write().unwrap() = w;
    Ok(n)
}

#[tauri::command]
pub async fn destiny_reload_wishlists(app: AppHandle) -> Res<usize> {
    let n = load_wishlists(&app).await?;
    if cached(&app.state::<AppState>(), 2).is_some() {
        refresh(&app, 2).await?;
    }
    Ok(n)
}

// ---------- Optimierer ----------

#[tauri::command]
pub async fn destiny_optimize(state: State<'_, AppState>, request: optimizer::Request) -> Res<optimizer::Output> {
    let inv = cached(&state, 2).ok_or("Inventar noch nicht geladen.")?;
    tauri::async_runtime::spawn_blocking(move || optimizer::optimize(&inv, &request))
        .await
        .map_err(|e| e.to_string())
}

// ---------- Fortschritt & Händler ----------

#[tauri::command]
pub async fn destiny_progress(app: AppHandle, state: State<'_, AppState>) -> Res<progress::Progress> {
    if state.destiny.last_profile.read().unwrap().is_none() {
        refresh(&app, 2).await?;
    }
    let d = ds(&state);
    let m = d.manifest(false).ok_or("Manifest fehlt.")?;
    let chars: Vec<String> = cached(&state, 2).map(|i| i.characters.iter().map(|c| c.id.clone()).collect()).unwrap_or_default();
    let r = d.last_profile.read().unwrap().clone().unwrap_or_default();
    Ok(progress::parse(&r, &m, &chars))
}

#[tauri::command]
pub async fn destiny_vendors(state: State<'_, AppState>, character: String) -> Res<Vec<vendors::Vendor>> {
    let inv = cached(&state, 2).ok_or("Inventar noch nicht geladen.")?;
    let d = ds(&state);
    let m = d.manifest(false).ok_or("Manifest fehlt.")?;
    let (mt, mid) = (inv.membership_type, inv.membership_id.clone());
    let v = api::get(&state.http, &d, &format!("/Destiny2/{mt}/Profile/{mid}/Character/{character}/Vendors/?components=400,402"), true).await?;
    let c = api::get(&state.http, &d, &format!("/Destiny2/{mt}/Profile/{mid}/?components=800"), true).await?;
    Ok(vendors::parse(&v, &c["profileCollectibles"]["data"], &c["characterCollectibles"]["data"][&character], &m))
}

// ---------- Inventar-Overlay ----------

#[tauri::command]
pub fn invpanel_toggle(app: AppHandle) {
    crate::overlay::toggle_invpanel(&app);
}

#[tauri::command]
pub fn invpanel_collapse(app: AppHandle, collapsed: bool) {
    crate::overlay::collapse_invpanel(&app, collapsed);
}

// ---------- Hintergrund: Aktualisieren & Farming ----------

pub fn start_background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let _ = load_wishlists(&app).await;
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let state = app.state::<AppState>();
            let running = state.live().running;
            if running.as_deref() != Some("destiny2") || !auth::status(&state.settings().bungie_client_id).logged_in {
                continue;
            }
            let Ok(inv) = refresh(&app, 2).await else { continue };
            if state.settings().destiny_farming {
                let steps = farming::plan(&inv, &protected_ids(&state));
                if !steps.is_empty() {
                    let d = ds(&state);
                    let _ = actions::execute(&state.http, &d, &inv, &steps).await;
                    let _ = app.emit("destiny-farming", json!({"moved": steps.len()}));
                    let _ = refresh(&app, 2).await;
                }
            }
        }
    });
}
