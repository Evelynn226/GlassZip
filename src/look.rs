pub fn cloak(hwnd: isize, hidden: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_CLOAK, DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute,
    };
    let flag = hidden as i32;
    let set = |attr| unsafe {
        DwmSetWindowAttribute(hwnd as _, attr, (&flag as *const i32).cast(), 4) >= 0
    };
    if hidden {
        set(DWMWA_TRANSITIONS_FORCEDISABLED as _);
    }
    let ok = set(DWMWA_CLOAK as _);
    if !hidden {
        set(DWMWA_TRANSITIONS_FORCEDISABLED as _);
    }
    ok
}
pub fn frame(hwnd: isize, maximized: bool) {
    let mut effects = rf_glass::GlassEffects::default();
    if maximized {
        effects.rim_edges = [0.; 4];
        effects.acrylic = 1.;
    }
    rf_glass::set_effects(hwnd, effects);
}

pub fn look(hwnd: isize, v: &serde_json::Value, maximized: bool) {
    let dark = crate::dark(v);
    let dwm = |id, n: i32| unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd as _,
            id,
            (&n as *const i32).cast(),
            4,
        )
    };
    dwm(20, dark as i32);
    dwm(33, 2);
    if v["glass"] == false {
        rf_glass::detach(hwnd);
        return;
    }
    let number = |k: &str, default| v[k].as_f64().unwrap_or(default) as f32;
    rf_glass::set_look(
        rf_glass::LookParams {
            frost: number("frost", 64.),
            tint: number("tint", 54.),
            saturation: number("saturation", 62.),
            refraction: number("refraction", 67.),
        }
        .clamped(),
    );
    if matches!(
        rf_glass::state(hwnd),
        rf_glass::GlassState::Starting | rf_glass::GlassState::Running
    ) {
        rf_glass::set_dark(hwnd, dark)
    } else {
        rf_glass::attach(hwnd, dark);
    }
    frame(hwnd, maximized);
}

// Avoid showing a blank browser for quickly listed archives. Never hold a
// slow archive or an unavailable capture session behind the cloak indefinitely.
pub fn pending(state: &rf_glass::GlassState, reading: bool, elapsed: std::time::Duration) -> bool {
    use std::time::Duration;
    (reading && elapsed < Duration::from_millis(120))
        || (*state == rf_glass::GlassState::Starting && elapsed < Duration::from_millis(500))
}
#[cfg(test)]
mod tests {
    use super::pending;
    use rf_glass::GlassState::*;
    use std::time::Duration;
    #[test]
    fn first_frame_wait_is_bounded() {
        let ms = Duration::from_millis;
        assert!(pending(&Starting, false, ms(220)));
        assert!(!pending(&Starting, true, ms(500)));
        assert!(!pending(&Running, false, ms(10)));
        assert!(!pending(&Off, false, ms(0)));
        assert!(!pending(&Failed("capture".into()), false, ms(0)));
        assert!(pending(&Running, true, ms(40)));
        assert!(!pending(&Running, true, ms(120)));
    }
}
