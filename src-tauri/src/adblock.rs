//! Werbeblocker für eingebettete Werkzeug-Seiten (z. B. apexseasons.online).
//! Anfragen an bekannte Werbe- und Tracking-Server werden in WebView2 abgefangen
//! und mit 403 beantwortet – auch aus iframes heraus.

/// Muster für WebView2-Filter (Platzhalter `*`).
const FILTERS: &[&str] = &[
    "*://*.googlesyndication.com/*",
    "*://*.doubleclick.net/*",
    "*://*.googleadservices.com/*",
    "*://*.googletagservices.com/*",
    "*://*.googletagmanager.com/*",
    "*://*.google-analytics.com/*",
    "*://adservice.google.com/*",
    "*://*.adtrafficquality.google/*",
    "*://fundingchoicesmessages.google.com/*",
    "*://*.amazon-adsystem.com/*",
    "*://*.adnxs.com/*",
    "*://*.taboola.com/*",
    "*://*.outbrain.com/*",
    "*://*.nitropay.com/*",
    "*://*.nitrocnct.com/*",
    "*://*.vntsm.com/*",
    "*://*.venatusmedia.com/*",
    "*://*.intergient.com/*",
    "*://*.intergi.com/*",
    "*://*.playwire.com/*",
];

/// Domains, deren Anfragen blockiert werden (inkl. Subdomains).
const HOSTS: &[&str] = &[
    "googlesyndication.com", "doubleclick.net", "googleadservices.com", "googletagservices.com",
    "googletagmanager.com", "google-analytics.com", "adservice.google.com", "adtrafficquality.google",
    "fundingchoicesmessages.google.com", "amazon-adsystem.com", "adnxs.com", "taboola.com", "outbrain.com",
    "nitropay.com", "nitrocnct.com",
    "vntsm.com", "venatusmedia.com", "intergient.com", "intergi.com", "playwire.com",
];

pub fn is_blocked(uri: &str) -> bool {
    let Ok(u) = url::Url::parse(uri) else { return false };
    let Some(host) = u.host_str() else { return false };
    HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

#[cfg(windows)]
pub fn install(win: &tauri::WebviewWindow) {
    let _ = win.with_webview(|pw| unsafe {
        if let Err(e) = install_inner(&pw.controller()) {
            eprintln!("Werbeblocker nicht aktiv: {e}");
        }
    });
}

#[cfg(not(windows))]
pub fn install(_win: &tauri::WebviewWindow) {}

#[cfg(windows)]
unsafe fn install_inner(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
) -> windows::core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::WebResourceRequestedEventHandler;
    use windows::core::{Interface, HSTRING, PWSTR};

    let core = controller.CoreWebView2()?;
    let env = core.cast::<ICoreWebView2_2>()?.Environment()?;
    let core22 = core.cast::<ICoreWebView2_22>().ok();
    for f in FILTERS {
        let f = HSTRING::from(*f);
        match &core22 {
            Some(c) => c.AddWebResourceRequestedFilterWithRequestSourceKinds(
                &f,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?,
            None => core.AddWebResourceRequestedFilter(&f, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?,
        }
    }
    let mut token = Default::default();
    core.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = PWSTR::null();
            args.Request()?.Uri(&mut uri)?;
            let s = webview2_com::take_pwstr(uri);
            if is_blocked(&s) {
                let resp = env.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::new())?;
                args.SetResponse(&resp)?;
            }
            Ok(())
        })),
        &mut token,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_blocked;

    #[test]
    fn blockt_werbung_aber_nicht_die_seite() {
        assert!(is_blocked("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js?client=x"));
        assert!(is_blocked("https://www.googletagmanager.com/gtag/js?id=G-1"));
        assert!(is_blocked("https://securepubads.g.doubleclick.net/x"));
        assert!(!is_blocked("https://apexseasons.online/tools/weapon-stats/"));
        assert!(!is_blocked("https://pablitoessasito.github.io/wt-bombing-calculator/"));
        assert!(!is_blocked("https://notdoubleclick.net/"));
        assert!(is_blocked("https://s.nitropay.com/ads-1.js"));
        assert!(!is_blocked("https://r6calls.com/"));
        assert!(is_blocked("https://hb.vntsm.com/v4/live/vms/sites/wzstats.gg/index.js"));
        assert!(is_blocked("https://cdn.intergient.com/1024/x/ramp.js"));
        assert!(!is_blocked("https://wzstats.gg/"));
    }
}
