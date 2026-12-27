// The menu loop sends WM_MEASUREITEM / WM_DRAWITEM synchronously. Keep labels
// at stable addresses until DestroyMenu has disposed of all child menus.
use modeltide::{platform::wide, window::px, THEMES};
use std::{cell::RefCell, mem, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::*, WindowsAndMessaging::*},
};

pub struct Menu {
    pub root: HMENU,
    items: RefCell<Vec<Box<Item>>>,
    font: HFONT,
    base: HBRUSH,
    hover: HBRUSH,
    ink: u32,
    muted: u32,
    dpi: f32,
}
struct Item {
    title: Vec<u16>,
    font: HFONT,
    base: HBRUSH,
    hover: HBRUSH,
    ink: u32,
    muted: u32,
    dpi: f32,
    submenu: bool,
}

impl Menu {
    pub unsafe fn new(theme: &str, dpi: f32) -> Self {
        let colors = &THEMES["themes"][theme]["colors"];
        let rgb = |key: &str| {
            u32::from_str_radix(&colors[key].as_str().unwrap()[1..], 16)
                .unwrap()
                .swap_bytes()
                >> 8
        };
        let font = CreateFontW(
            -px(13., dpi),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            0,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        Self {
            root: CreatePopupMenu(),
            items: RefCell::new(vec![]),
            font,
            base: CreateSolidBrush(rgb("bg")),
            hover: CreateSolidBrush(rgb("hover")),
            ink: rgb("ink"),
            muted: rgb("muted"),
            dpi,
        }
    }
    pub unsafe fn append(&self, menu: HMENU, flags: u32, id: usize, title: &str) {
        let item = Box::new(Item {
            title: wide(title),
            font: self.font,
            base: self.base,
            hover: self.hover,
            ink: self.ink,
            muted: self.muted,
            dpi: self.dpi,
            submenu: flags & MF_POPUP != 0,
        });
        AppendMenuW(
            menu,
            flags | MF_OWNERDRAW,
            id,
            (&*item as *const Item).cast(),
        );
        self.items.borrow_mut().push(item);
    }
    pub unsafe fn show(&self, hwnd: HWND) -> i32 {
        let info = MENUINFO {
            cbSize: mem::size_of::<MENUINFO>() as u32,
            fMask: MIM_BACKGROUND | MIM_APPLYTOSUBMENUS,
            hbrBack: self.base,
            ..Default::default()
        };
        SetMenuInfo(self.root, &info);
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let result = TrackPopupMenu(
            self.root,
            TPM_RIGHTBUTTON | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        result
    }
}
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.root);
            DeleteObject(self.font);
            DeleteObject(self.base);
            DeleteObject(self.hover);
        }
    }
}
pub unsafe fn measure(param: isize) -> isize {
    let m = &mut *(param as *mut MEASUREITEMSTRUCT);
    if m.CtlType != ODT_MENU || m.itemData == 0 {
        return 0;
    }
    let it = &*(m.itemData as *const Item);
    let dc = GetDC(null_mut());
    let old = SelectObject(dc, it.font);
    let mut size = SIZE::default();
    GetTextExtentPoint32W(dc, it.title.as_ptr(), it.title.len() as i32 - 1, &mut size);
    SelectObject(dc, old);
    ReleaseDC(null_mut(), dc);
    m.itemWidth = (size.cx + px(40., it.dpi)) as u32;
    m.itemHeight = px(28., it.dpi) as u32;
    1
}
pub unsafe fn draw(param: isize) -> isize {
    let m = &*(param as *const DRAWITEMSTRUCT);
    if m.CtlType != ODT_MENU || m.itemData == 0 {
        return 0;
    }
    let it = &*(m.itemData as *const Item);
    let dc = m.hDC;
    let save = SaveDC(dc);
    let mut r = m.rcItem;
    FillRect(
        dc,
        &r,
        if m.itemState & ODS_SELECTED != 0 {
            it.hover
        } else {
            it.base
        },
    );
    SelectObject(dc, it.font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(
        dc,
        if m.itemState & (ODS_DISABLED | ODS_GRAYED) != 0 {
            it.muted
        } else {
            it.ink
        },
    );
    let flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
    if m.itemState & ODS_CHECKED != 0 {
        r.left += px(7., it.dpi);
        DrawTextW(dc, wide("✓").as_ptr(), -1, &mut r, flags);
    }
    r.left = m.rcItem.left + px(27., it.dpi);
    DrawTextW(dc, it.title.as_ptr(), -1, &mut r, flags);
    if it.submenu {
        r.right -= px(11., it.dpi);
        DrawTextW(dc, wide("›").as_ptr(), -1, &mut r, flags | DT_RIGHT);
    }
    RestoreDC(dc, save);
    1
}
