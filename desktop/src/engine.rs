//! The engine that draws the page, on Linux only: how often it does so.

use std::ffi::{CStr, OsStr};

use webkit2gtk::glib::translate::ToGlibPtr;
use webkit2gtk::{WebView, WebViewExt, ffi};

/// WebKit's own name of the preference that halves the frames of a monitor above 60 Hz.
const NEAR_60: &CStr = c"PreferPageRenderingUpdatesNear60FPS";

/// Whether the page drives the frames of its movement itself (`ui/src/lib/ui/frames.ts`).
pub fn page_drives_frames() -> bool {
    // SAFETY: both functions only return a number of the linked library.
    let version = unsafe {
        (
            ffi::webkit_get_major_version(),
            ffi::webkit_get_minor_version(),
        )
    };
    let dmabuf_off = std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER");
    drives(version, dmabuf_off.as_deref())
}

/// Only 2.54 without acceleration, the engine this was measured on. 2.52 would draw more updates
/// than the monitor shows, and from 2.56 on the engine knows the pace of the monitor by itself.
fn drives(version: (u32, u32), dmabuf_off: Option<&OsStr>) -> bool {
    version == (2, 54) && dmabuf_off.is_some_and(|v| v != "0")
}

/// Lets the page draw as often as the monitor shows: by default WebKit divides 120 Hz to 60 and
/// 165 to 82. An engine that does not know the preference keeps its pace.
pub fn full_pace(view: &WebView) {
    let Some(settings) = view.settings() else {
        return;
    };
    // SAFETY: the list is ours until the unref below, its features live as long as it does, and
    // `settings` outlives the block. WebKit runs on this, the main thread.
    unsafe {
        let all = ffi::webkit_settings_get_all_features();
        for i in 0..ffi::webkit_feature_list_get_length(all) {
            let feature = ffi::webkit_feature_list_get(all, i);
            if CStr::from_ptr(ffi::webkit_feature_get_identifier(feature)) == NEAR_60 {
                ffi::webkit_settings_set_feature_enabled(settings.to_glib_none().0, feature, 0);
            }
        }
        ffi::webkit_feature_list_unref(all);
    }
}

#[cfg(test)]
mod tests {
    use super::drives;
    use std::ffi::OsStr;

    #[test]
    fn the_page_drives_frames_only_in_the_measured_engine_without_acceleration() {
        let off = Some(OsStr::new("1"));
        assert!(drives((2, 54), off));
        assert!(!drives((2, 52), off));
        assert!(!drives((2, 56), off));
        assert!(!drives((2, 54), None));
        assert!(!drives((2, 54), Some(OsStr::new("0"))));
    }
}
