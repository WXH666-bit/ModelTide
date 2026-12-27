// GDI+ writes premultiplied pixels straight into a layered window. Its transparent
// pixels allow click-through without a resident browser or a full-screen hook.
use anyhow::{ensure, Result};
use modeltide::{platform::wide, sibling, t, window::px};
use serde_json::Value;
use std::ptr::{null, null_mut};
use std::result::Result::Ok;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus::*},
    UI::WindowsAndMessaging::*,
};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Action {
    Refresh,
    Settings,
    Details,
}
pub fn action(x: f32, y: f32) -> Action {
    if (11.0..=50.0).contains(&y) {
        if (364.0..403.0).contains(&x) {
            return Action::Refresh;
        }
        if (403.0..443.0).contains(&x) {
            return Action::Settings;
        }
    }
    Action::Details
}
pub fn number(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',')
        }
        out.push(c)
    }
    out
}
pub struct Face {
    token: usize,
    logo: *mut GpImage,
    pub reveal: f32,
    pub hover: Option<Action>,
    pub active: bool,
    pub angle: f32,
    pub usage: Value,
    pub old: Value,
    pub blend: f32,
}
impl Drop for Face {
    fn drop(&mut self) {
        unsafe {
            if !self.logo.is_null() {
                GdipDisposeImage(self.logo);
            }
            GdiplusShutdown(self.token);
        }
    }
}
impl Face {
    pub fn new() -> Result<Self> {
        Self::with_logo(&sibling("ui").join("assets/logo.png"))
    }
    fn with_logo(path: &std::path::Path) -> Result<Self> {
        let mut token = 0;
        let mut logo = null_mut();
        unsafe {
            let cfg = GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            ensure!(GdiplusStartup(&mut token, &cfg, null_mut()) == 0, "GDI+");
            GdipLoadImageFromFile(wide(path).as_ptr(), &mut logo);
        }
        Ok(Self {
            token,
            logo,
            reveal: 0.,
            hover: None,
            active: false,
            angle: 0.,
            usage: Value::Null,
            old: Value::Null,
            blend: 1.,
        })
    }
    pub unsafe fn paint(&self, hwnd: HWND, scale: f32, cfg: &Value, error: bool) -> Result<()> {
        let (cx, cy) = (px(464., scale), px(164., scale));
        self.render(scale, cfg, error)?.show(hwnd, cx, cy)
    }
    unsafe fn render(&self, scale: f32, cfg: &Value, error: bool) -> Result<Surface> {
        let surface = Surface::new(px(464., scale), px(164., scale))?;
        let g = surface.g;
        GdipScaleWorldTransform(g, scale, scale, MatrixOrderPrepend);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
        GdipGraphicsClear(g, 0);
        let mut brush = null_mut();
        GdipCreateSolidFill(0x01ffffff, &mut brush);
        GdipFillRectangle(g, brush.cast(), 177., 0., 110., 13.);
        GdipDeleteBrush(brush.cast());
        let p = self.reveal;
        let w = 106. + 356. * p;
        let h = 5. + 154. * p;
        let x = 232. - w / 2.;
        let y = 4. - 2. * p;
        let d = 5. + 66. * p;
        let mut path = null_mut();
        GdipCreatePath(FillModeWinding, &mut path);
        for (a, b, start) in [
            (x, y, 180.),
            (x + w - d, y, 270.),
            (x + w - d, y + h - d, 0.),
            (x, y + h - d, 90.),
        ] {
            GdipAddPathArc(path, a, b, d, d, start, 90.);
        }
        GdipClosePathFigure(path);
        let colors = if p == 0. {
            [0xfff3f1ff, 0xffdbd7f8, 0xffc0b8ee, 0xffb4abe9]
        } else {
            match cfg["theme"].as_str() {
                Some("light") => [0xebfcfbff, 0xdbe9ebff, 0xdbe1e6ff, 0xeaf6f2ff],
                Some("dark") => [0xe3474750, 0xdb292930, 0xdb1d1e25, 0xe036343d],
                _ => [0xd65b5d96, 0xd02d2d55, 0xd042457d, 0xd87273ab],
            }
        };
        let mut gradient = null_mut();
        let bounds = RectF {
            X: x,
            Y: y,
            Width: w,
            Height: h,
        };
        GdipCreateLineBrushFromRect(
            &bounds,
            colors[0],
            colors[3],
            LinearGradientModeVertical,
            WrapModeTile,
            &mut gradient,
        );
        GdipSetLinePresetBlend(gradient, colors.as_ptr(), [0., 0.33, 0.67, 1.].as_ptr(), 4);
        GdipFillPath(g, gradient.cast(), path);
        GdipDeleteBrush(gradient.cast());
        let mut rim = null_mut();
        GdipCreatePen1(
            if p == 0. { 0x70403973 } else { 0x99eae5ff },
            1.1,
            UnitPixel,
            &mut rim,
        );
        GdipDrawPath(g, rim, path);
        GdipDeletePen(rim);
        if p > 0.4 {
            GdipSetClipPath(g, path, CombineModeReplace);
            GdipTranslateWorldTransform(g, 0., -12. * (1. - p), MatrixOrderPrepend);
            self.content(g, cfg, error);
        }
        GdipDeletePath(path);
        Ok(surface)
    }
    unsafe fn content(&self, g: *mut GpGraphics, cfg: &Value, error: bool) {
        let lang = cfg["language"].as_str().unwrap();
        let label = |k| t(lang, k);
        let light = cfg["theme"] == "light";
        let ink = if light { 0xff25222b } else { 0xffffffff };
        let accent = if light { 0xff684a98 } else { 0xffe3d9ff };
        let mut pen = null_mut();
        GdipCreatePen1(ink, 1.55, UnitPixel, &mut pen);
        if !self.logo.is_null() {
            GdipDrawImageRect(g, self.logo, 31., 11., 46., 46.);
        }
        let text = |s: &str, x: f32, y: f32, size: f32, bold: bool, limit: f32| {
            draw_text(g, ink, s, x, y, size, bold, limit)
        };
        text("ModelTide", 86., 18., 17., true, 180.);
        if let Some(act @ (Action::Refresh | Action::Settings)) = self.hover {
            dot(
                g,
                if act == Action::Refresh { 384. } else { 423. },
                30.,
                16.,
                if light { 0x182b2244 } else { 0x22ffffff },
            );
        }
        let mut state = 0;
        GdipSaveGraphics(g, &mut state);
        GdipTranslateWorldTransform(g, 384., 30., MatrixOrderPrepend);
        if self.active {
            GdipRotateWorldTransform(g, self.angle, MatrixOrderPrepend);
        }
        for _ in 0..2 {
            GdipDrawArc(g, pen, -8., -8., 16., 16., 180., 151.);
            GdipDrawLine(g, pen, 7., -9., 7., -4.);
            GdipDrawLine(g, pen, 7., -4., 2., -4.);
            GdipRotateWorldTransform(g, 180., MatrixOrderPrepend);
        }
        GdipRestoreGraphics(g, state);
        let cog = [
            (421, 21),
            (425, 21),
            (426, 23),
            (429, 24),
            (431, 27),
            (429, 30),
            (431, 33),
            (429, 36),
            (426, 37),
            (425, 39),
            (421, 39),
            (420, 37),
            (417, 36),
            (415, 33),
            (417, 30),
            (415, 27),
            (417, 24),
            (420, 23),
            (421, 21),
        ]
        .map(|(x, y)| PointF {
            X: x as f32,
            Y: y as f32,
        });
        GdipDrawLines(g, pen, cog.as_ptr(), cog.len() as i32);
        GdipDrawEllipse(g, pen, 419.8, 26.8, 6.4, 6.4);
        if error {
            dot(g, 395., 20., 3.5, 0xffff995d)
        }
        text(label("miniToday"), 33., 60., 13., false, 175.);
        let display = |key: &str| {
            let Some(n) = self.usage["summary"][key].as_i64() else {
                return if self.usage["coverage"]["state"] == "indexing" {
                    "···".to_string()
                } else {
                    "—".to_string()
                };
            };
            let old = self.old["summary"][key].as_i64().unwrap_or(n);
            number(old + ((n - old) as f64 * self.blend as f64).round() as i64)
        };
        let end = text(&display("total"), 31., 76., 25., true, 169.);
        text("Tokens", end + 3., 87., 14., false, 57.);
        self.trend(g, accent, light);
        GdipSetPenColor(pen, if light { 0x302e2552 } else { 0x55ffffff });
        GdipSetPenWidth(pen, 0.9);
        GdipDrawLine(g, pen, 28., 117., 436., 117.);
        for (x, arrow, key) in [(32., "↘", "input"), (201., "↗", "output")] {
            let end = text(
                &format!("{arrow}  {}", label(key)),
                x,
                127.,
                13.,
                false,
                68.,
            );
            text(
                &display(key),
                end + 4.,
                126.,
                14.,
                true,
                if x < 100. { 195. } else { 362. } - end - 4.,
            );
        }
        text(
            label("details"),
            if lang == "en" { 375. } else { 390. },
            127.,
            13.,
            false,
            50.,
        );
        GdipSetPenColor(pen, ink);
        GdipSetPenWidth(pen, 1.55);
        GdipDrawLine(g, pen, 429., 133., 433., 137.);
        GdipDrawLine(g, pen, 433., 137., 429., 141.);
        GdipDeletePen(pen);
    }
    unsafe fn trend(&self, g: *mut GpGraphics, accent: u32, light: bool) {
        let Some(hours) = self.usage["buckets"].as_array() else {
            return;
        };
        let mut points: Vec<_> = hours
            .iter()
            .enumerate()
            .filter_map(|(i, h)| {
                let v = h["total"].as_f64()?;
                let old = self.old["buckets"][i]["total"].as_f64().unwrap_or(v);
                Some((i as f32, (old + (v - old) * self.blend as f64) as f32))
            })
            .collect();
        let Some(&(last, _)) = points.last() else {
            return;
        };
        let peak = points.iter().map(|p| p.1).fold(1., f32::max);
        for (x, y) in &mut points {
            *x = 262. + 169. * (*x) / last.max(1.);
            *y = 104. - 38. * (*y) / peak
        }
        let (tx, ty) = *points.last().unwrap();
        if points.len() > 1 {
            let mut path = null_mut();
            GdipCreatePath(FillModeWinding, &mut path);
            for pair in points.windows(2) {
                let ((x, y), (x2, y2)) = (pair[0], pair[1]);
                let mid = (x + x2) / 2.;
                GdipAddPathBezier(path, x, y, mid, y, mid, y2, x2, y2);
            }
            let mut pen = null_mut();
            GdipCreatePen1(accent, 1.7, UnitPixel, &mut pen);
            GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
            GdipAddPathLine(path, tx, 108., points[0].0, 108.);
            let mut fill = null_mut();
            GdipCreateLineBrushFromRect(
                &RectF {
                    X: 262.,
                    Y: 65.,
                    Width: 169.,
                    Height: 44.,
                },
                if light { 0x5e8f65d0 } else { 0x87b499ff },
                0x00b499ff,
                LinearGradientModeVertical,
                WrapModeTile,
                &mut fill,
            );
            GdipFillPath(g, fill.cast(), path);
            GdipDeleteBrush(fill.cast());
            GdipDeletePath(path);
        }
        dot(g, tx, ty, 2.7, accent);
    }
}
unsafe fn dot(g: *mut GpGraphics, x: f32, y: f32, r: f32, color: u32) {
    let mut brush = null_mut();
    GdipCreateSolidFill(color, &mut brush);
    GdipFillEllipse(g, brush.cast(), x - r, y - r, r * 2., r * 2.);
    GdipDeleteBrush(brush.cast());
}
unsafe fn draw_text(
    g: *mut GpGraphics,
    color: u32,
    text: &str,
    x: f32,
    mut y: f32,
    mut size: f32,
    bold: bool,
    limit: f32,
) -> f32 {
    let name = wide(if text.is_ascii() {
        "Segoe UI"
    } else {
        "Microsoft YaHei UI"
    });
    let s = wide(text);
    let mut family = null_mut();
    let mut font = null_mut();
    if GdipCreateFontFamilyFromName(name.as_ptr(), null_mut(), &mut family) != 0 {
        GdipGetGenericFontFamilySansSerif(&mut family);
    }
    let mut bounds = RectF::default();
    let mut layout = RectF {
        X: x,
        Y: y,
        Width: 0.,
        Height: 0.,
    };
    for attempt in 0..2 {
        GdipCreateFont(
            family,
            size,
            if bold {
                FontStyleBold
            } else {
                FontStyleRegular
            },
            UnitPixel,
            &mut font,
        );
        GdipMeasureString(
            g,
            s.as_ptr(),
            -1,
            font,
            &layout,
            null(),
            &mut bounds,
            null_mut(),
            null_mut(),
        );
        if attempt == 1 || bounds.Width <= limit + 0.2 {
            break;
        }
        let next = size * limit / bounds.Width;
        y += size - next;
        layout.Y = y;
        size = next;
        GdipDeleteFont(font);
        font = null_mut();
    }
    if !font.is_null() {
        let mut brush = null_mut();
        GdipCreateSolidFill(color, &mut brush);
        GdipDrawString(g, s.as_ptr(), -1, font, &layout, null(), brush.cast());
        GdipDeleteBrush(brush.cast());
        GdipDeleteFont(font);
    }
    GdipDeleteFontFamily(family);
    x + bounds.Width.min(limit)
}

#[derive(Default)]
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    image: *mut GpBitmap,
    g: *mut GpGraphics,
}
impl Surface {
    unsafe fn new(width: i32, height: i32) -> Result<Self> {
        let mut s = Self::default();
        s.dc = CreateCompatibleDC(null_mut());
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let mut bits = null_mut();
        s.bmp = CreateDIBSection(s.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ensure!(!s.bmp.is_null(), "CreateDIBSection");
        s.old = SelectObject(s.dc, s.bmp);
        const PARGB: i32 = 0x000e200b;
        ensure!(
            GdipCreateBitmapFromScan0(width, height, width * 4, PARGB, bits.cast(), &mut s.image)
                == 0,
            "GDI bitmap"
        );
        ensure!(
            GdipGetImageGraphicsContext(s.image.cast(), &mut s.g) == 0,
            "GDI graphics"
        );
        Ok(s)
    }
    unsafe fn show(&mut self, hwnd: HWND, cx: i32, cy: i32) -> Result<()> {
        GdipFlush(self.g, FlushIntentionSync);
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            BlendFlags: 0,
        };
        ensure!(
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                null(),
                &SIZE { cx, cy },
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA
            ) != 0,
            "UpdateLayeredWindow: {}",
            std::io::Error::last_os_error()
        );
        Ok(())
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.g.is_null() {
                GdipDeleteGraphics(self.g);
            }
            if !self.image.is_null() {
                GdipDisposeImage(self.image.cast());
            }
            if !self.old.is_null() {
                SelectObject(self.dc, self.old);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/widget.rs"]
mod tests;
