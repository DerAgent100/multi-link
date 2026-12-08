/// Feste Liste der unterstützten Spiele.
pub struct GameDef {
    pub id: &'static str,
    pub name: &'static str,
    pub steam_appid: Option<u32>,
    /// Prozessnamen (Kleinschreibung egal), an denen das laufende Spiel erkannt wird
    pub processes: &'static [&'static str],
    /// Teilstrings für die Suche in der Windows-Programmliste
    pub uninstall: &'static [&'static str],
    pub color: &'static str,
    /// Woher Statistiken kommen: bungie, bungie_d1, wargaming, warthunder, vrchat, none
    pub stats: &'static str,
}

pub const GAMES: &[GameDef] = &[
    GameDef {
        id: "destiny2",
        name: "Destiny 2",
        steam_appid: Some(1085660),
        processes: &["destiny2.exe"],
        uninstall: &["Destiny 2"],
        color: "#38bdf8",
        stats: "bungie",
    },
    GameDef {
        id: "destiny1",
        name: "Destiny",
        steam_appid: None,
        processes: &[],
        uninstall: &[],
        color: "#7dd3fc",
        stats: "bungie_d1",
    },
    GameDef {
        id: "wot",
        name: "World of Tanks",
        steam_appid: Some(1407200),
        processes: &["worldoftanks.exe"],
        uninstall: &["World of Tanks"],
        color: "#84cc16",
        stats: "wargaming",
    },
    GameDef {
        id: "warthunder",
        name: "War Thunder",
        steam_appid: Some(236390),
        processes: &["aces.exe"],
        uninstall: &["War Thunder"],
        color: "#f97316",
        stats: "warthunder",
    },
    GameDef {
        id: "vrchat",
        name: "VRChat",
        steam_appid: Some(438100),
        processes: &["vrchat.exe"],
        uninstall: &["VRChat"],
        color: "#c084fc",
        stats: "vrchat",
    },
    GameDef {
        id: "minecraft",
        name: "Minecraft",
        steam_appid: None,
        processes: &[],
        uninstall: &[],
        color: "#6fbf3f",
        stats: "none",
    },
    GameDef {
        id: "apex",
        name: "Apex Legends",
        steam_appid: Some(1172470),
        processes: &["r5apex.exe", "r5apex_dx12.exe"],
        uninstall: &["Apex Legends"],
        color: "#ef4444",
        stats: "none",
    },
    GameDef {
        id: "r6",
        name: "Rainbow Six Siege",
        steam_appid: Some(359550),
        processes: &["rainbowsix.exe", "rainbowsix_vulkan.exe", "rainbowsix_be.exe"],
        uninstall: &["Rainbow Six"],
        color: "#eab308",
        stats: "none",
    },
    GameDef {
        id: "cod",
        name: "Call of Duty",
        steam_appid: Some(1938090),
        processes: &["cod.exe", "cod24-cod.exe", "codhq.exe"],
        uninstall: &["Call of Duty"],
        color: "#22c55e",
        stats: "none",
    },
    GameDef {
        id: "outlast",
        name: "The Outlast Trials",
        steam_appid: Some(1304930),
        processes: &["totclient-win64-shipping.exe", "outlasttrials.exe"],
        uninstall: &["Outlast Trials"],
        color: "#94a3b8",
        stats: "none",
    },
];

pub fn get(id: &str) -> Option<&'static GameDef> {
    GAMES.iter().find(|g| g.id == id)
}
