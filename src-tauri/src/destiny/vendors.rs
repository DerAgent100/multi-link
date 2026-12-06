//! Händler: was sie heute verkaufen, inkl. „fehlt in der Sammlung“.

use super::api;
use super::manifest::Manifest;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone, Default)]
pub struct Cost {
    pub name: String,
    pub icon: String,
    pub quantity: i64,
}

#[derive(Serialize, Clone, Default)]
pub struct Sale {
    pub hash: u32,
    pub name: String,
    pub icon: String,
    pub tier: i64,
    pub type_name: String,
    pub costs: Vec<Cost>,
    pub missing: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct Vendor {
    pub hash: u32,
    pub name: String,
    pub subtitle: String,
    pub icon: String,
    pub refresh: String,
    pub sales: Vec<Sale>,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// `vendors` = Antwort von GetVendors (400, 402), `collectibles` = Profil-Komponente 800
pub fn parse(vendors: &Value, collectibles: &Value, char_collectibles: &Value, m: &Manifest) -> Vec<Vendor> {
    let mut out = vec![];
    let Some(list) = vendors["vendors"]["data"].as_object() else { return out };
    for (vh, vdata) in list {
        if !vdata["enabled"].as_bool().unwrap_or(true) {
            continue;
        }
        let Ok(vhash) = vh.parse::<u32>() else { continue };
        let Some(vdef) = m.def("DestinyVendorDefinition", vhash) else { continue };
        let name = s(&vdef["displayProperties"]["name"]);
        if name.is_empty() {
            continue;
        }
        let mut sales = vec![];
        for sale in vendors["sales"]["data"][vh]["saleItems"].as_object().into_iter().flat_map(|o| o.values()) {
            let Some(ih) = sale["itemHash"].as_u64() else { continue };
            let Some(idef) = m.item(ih as u32) else { continue };
            let iname = s(&idef["displayProperties"]["name"]);
            if iname.is_empty() || idef["redacted"].as_bool().unwrap_or(false) {
                continue;
            }
            let ch = idef["collectibleHash"].as_u64().map(|h| h.to_string());
            let missing = ch.is_some_and(|h| {
                let state = collectibles["collectibles"][&h]["state"]
                    .as_i64()
                    .or_else(|| char_collectibles["collectibles"][&h]["state"].as_i64());
                state.is_some_and(|st| st & 1 != 0)
            });
            let costs = sale["costs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| {
                    let cdef = m.item(c["itemHash"].as_u64()? as u32)?;
                    Some(Cost {
                        name: s(&cdef["displayProperties"]["name"]),
                        icon: api::icon(cdef["displayProperties"]["icon"].as_str().unwrap_or("")),
                        quantity: c["quantity"].as_i64().unwrap_or(0),
                    })
                })
                .collect();
            sales.push(Sale {
                hash: ih as u32,
                name: iname,
                icon: api::icon(idef["displayProperties"]["icon"].as_str().unwrap_or("")),
                tier: idef["inventory"]["tierType"].as_i64().unwrap_or(0),
                type_name: s(&idef["itemTypeDisplayName"]),
                costs,
                missing,
            });
        }
        if sales.is_empty() {
            continue;
        }
        sales.truncate(40);
        out.push(Vendor {
            hash: vhash,
            name,
            subtitle: s(&vdef["displayProperties"]["subtitle"]),
            icon: api::icon(vdef["displayProperties"]["smallTransparentIcon"].as_str().or(vdef["displayProperties"]["icon"].as_str()).unwrap_or("")),
            refresh: s(&vdata["nextRefreshDate"]),
            sales,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
