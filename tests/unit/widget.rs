use super::*;
use serde_json::json;

#[test]
fn widget_starts_in_the_configured_layer_before_first_show() {
    for top in [true, false] {
        let style = crate::widget::window_style(&json!({"alwaysOnTop": top}));
        let class = format!("ModelTideTestWidget{top}");
        unsafe {
            let hwnd = modeltide::window::create(&class, "ModelTide", style, Some(DefWindowProcW))
                .unwrap();
            let actual = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            DestroyWindow(hwnd);
            assert_eq!(actual & WS_EX_TOPMOST != 0, top);
            assert_ne!(actual & WS_EX_NOACTIVATE, 0);
        }
    }
}

#[test]
fn visibility() {
    for only in [true, false] {
        for usable in [true, false] {
            for active in [true, false] {
                assert_eq!(
                    crate::widget::visible(only, usable, active),
                    !only || (usable && active)
                );
            }
        }
    }
}
#[test]
fn widget_theme_and_hit_areas() {
    let dir = std::path::Path::new("tests/tmp/widget");
    std::fs::create_dir_all(dir).unwrap();
    let mut face = Face::with_logo(std::path::Path::new("src/ui/assets/logo.png")).unwrap();
    assert!(!face.logo.is_null());
    let pixel = |s: &Surface, x, y| unsafe {
        let mut c = 0;
        assert_eq!(GdipBitmapGetPixel(s.image, x, y, &mut c), 0);
        c
    };
    let handle = unsafe { face.render(1., &Value::Null, false) }.unwrap();
    assert!(pixel(&handle, 232, 6) >> 24 >= 180);
    assert!(pixel(&handle, 232, 0) >> 24 > 0);
    assert_eq!(pixel(&handle, 232, 30), 0);
    assert_eq!(pixel(&handle, 100, 6), 0);
    face.reveal = 1.;
    face.usage = json!({"summary":{"input":12345678,"output":554322,"total":12900000},
   "buckets":([12000,52000,43000,95500,141000,69000,114000,209000,58000,93000,135130,263000].map(|total|json!({"total":total})))});
    let mut colors = std::collections::HashSet::new();
    for theme in ["violet", "light", "dark"] {
        let cfg = json!({"theme":theme,"language":if theme=="light"{"en"}else{"zh-CN"}});
        let frame = unsafe { face.render(1.5, &cfg, false) }.unwrap();
        let fill = pixel(&frame, 342, 122);
        assert!(fill >> 24 > 180 && fill >> 24 < 255);
        assert!(colors.insert(fill));
        assert_eq!(pixel(&frame, 0, 0), 0);
        let png = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        unsafe {
            assert_eq!(
                GdipSaveImageToFile(
                    frame.image.cast(),
                    wide(dir.join(format!("{theme}.png"))).as_ptr(),
                    &png,
                    null()
                ),
                0
            )
        }
    }
    assert!(action(384., 30.) == Action::Refresh);
    assert!(action(423., 30.) == Action::Settings);
    assert!(action(232., 6.) == Action::Details);
}
