//! Whether the person has their system dark: its apps' mode on Windows and the effective appearance on macOS, both as winit has them, and on Linux the
//! setting `color-scheme` of the desktop's portal (org.freedesktop.portal.Settings, namespace org.freedesktop.appearance).
//!
//! Residual. Not covered: a Linux desktop without that portal, where Chrome asks its toolkit's theme. The next diff builds: that by
//! `gtk-application-prefer-dark-theme` and the theme's name in GTK's settings.ini, and KDE's kdeglobals. Absence shows as: a light window in a dark desktop.

use winit::window::{Theme, Window};

#[cfg(target_os = "linux")]
pub use portal::follow;

pub fn is_dark(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    if portal::is_dark() {
        return true;
    }
    window.theme() == Some(Theme::Dark)
}

#[cfg(target_os = "linux")]
mod portal {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    use apiclient_dbus::{Bus, Failed, Value};

    const SERVICE: &str = "org.freedesktop.portal.Desktop";
    const AT: &str = "/org/freedesktop/portal/desktop";
    const SETTINGS: &str = "org.freedesktop.portal.Settings";
    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";
    /// "Prefer dark appearance".
    const DARK: u32 = 1;

    /// How long the first window waits for the answer, so that no page begins in the other scheme: a portal that runs has it sooner.
    const FIRST: Duration = Duration::from_millis(200);
    /// As good as without an end.
    const EVER: Duration = Duration::from_secs(u32::MAX as u64);

    static IS_DARK: AtomicBool = AtomicBool::new(false);

    pub fn is_dark() -> bool {
        IS_DARK.load(Ordering::Relaxed)
    }

    /// Asks for it, and has `turned` be called each time that it is another, from a thread of its own.
    pub fn follow(turned: impl Fn() + Send + 'static) {
        let (tell, told) = mpsc::channel();
        let tells = move |is_dark: bool| {
            if IS_DARK.swap(is_dark, Ordering::Relaxed) != is_dark {
                turned();
            }
            // The first window waits for the first of them alone.
            let _ = tell.send(());
        };
        let begun = std::thread::Builder::new()
            .name("system scheme".to_owned())
            .spawn(move || {
                if let Err(Failed::Said(why)) = hears(tells) {
                    eprintln!("[window] the desktop does not say whether it is dark: {why}");
                }
            });
        if begun.is_ok() {
            let _ = told.recv_timeout(FIRST);
        }
    }

    fn hears(tells: impl Fn(bool)) -> Result<(), Failed> {
        let mut bus = Bus::of_person().ok_or(Failed::Absent)?;
        // Before it is asked, so that no change falls between the two.
        bus.listens(SETTINGS)?;
        let asked = [NAMESPACE, KEY].map(|of| Value::Text(of.to_owned()));
        let now = bus.call(SERVICE, AT, &format!("{SETTINGS}.Read"), &asked)?;
        tells(now.first().and_then(Value::number) == Some(DARK));
        loop {
            let said = bus.signal(AT, "SettingChanged", EVER)?;
            if let Some(is_dark) = turns(&said) {
                tells(is_dark);
            }
        }
    }

    /// What "SettingChanged" says of it, or none where that is of another setting.
    fn turns(said: &[Value]) -> Option<bool> {
        let [namespace, key, now] = said else {
            return None;
        };
        let is_it = namespace.text() == Some(NAMESPACE) && key.text() == Some(KEY);
        is_it.then(|| now.number() == Some(DARK))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_change_of_another_setting_is_none_of_it() {
            let said = |key: &str, now| {
                let [namespace, key] = [NAMESPACE, key].map(|of| Value::Text(of.to_owned()));
                turns(&[namespace, key, Value::Variant(Box::new(now))])
            };
            assert_eq!(said(KEY, Value::Number(1)), Some(true));
            // "Prefer light appearance", and "no preference".
            assert_eq!(said(KEY, Value::Number(2)), Some(false));
            assert_eq!(said(KEY, Value::Number(0)), Some(false));
            assert_eq!(said("accent-color", Value::Number(1)), None);
        }
    }
}
