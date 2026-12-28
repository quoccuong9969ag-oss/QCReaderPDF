//! Hàng tab file: mỗi tab giữ một tài liệu riêng. Tab đang xem nằm ở `App::l`, các tab khác cất trong `App::cat`.
use super::*;

/// Chiều cao hàng tab ở 96 dpi.
pub(super) const CAO_HANG: i32 = 28;

/// Tài liệu của tab đang bị che, kèm những gì cửa sổ cần nhớ về nó.
pub(super) struct Cat {
    pub l: Loi,
    pub da_luu: Option<PathBuf>,
    lo_tt: Option<qc::ThongTinLo>,
    pub kieu_khung: Khung,
    pub loi_nhan: String,
    /// Có trang vừa OCR xong trong lúc tab bị che, mà chưa soát chỗ nào.
    pub moi_doc: bool,
}

/// Các tab file. `cat[dang]` luôn là None vì tài liệu đó đang nằm ở `App::l`.
pub(super) struct Tep {
    pub h: HWND,
    pub cat: Vec<Option<Cat>>,
    pub dang: usize,
    /// Mép trái, bề rộng từng tab; mục cuối là nút mở thêm.
    o: Vec<(i32, i32)>,
    /// Chỗ con trỏ chuột: tab nào, có ở dấu đóng không.
    re: Option<(usize, bool)>,
}
impl Default for Tep {
    fn default() -> Self {
        Self { h: null_mut(), cat: vec![None], dang: 0, o: vec![], re: None }
    }
}

/// Bề rộng mỗi tab khi `n` tab có bề rộng tự nhiên `r` phải nằm vừa `cho`; hẹp nhất là `it`.
fn chia(r: &[i32], cho: i32, it: i32) -> Vec<i32> {
    // Hạ dần mức trần cho tới khi vừa, nên tab có tên ngắn không bị cắt oan
    let mut tran = r.iter().copied().max().unwrap_or(0);
    while tran > it && r.iter().map(|v| *v.min(&tran)).sum::<i32>() > cho {
        tran -= 1;
    }
    r.iter().map(|v| *v.min(&tran.max(it))).collect()
}

fn ten_tep(l: &Loi) -> String {
    let t = l.nguon.first().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    format!("{}{t}", if l.da_doi { "*" } else { "" })
}

impl App {
    pub(super) fn dung_tep(&mut self) {
        self.t.h = self.tao("QCFTep", "", 0, 0, self.chinh, 0);
        self.chi_dan(self.t.h, " ");
    }

    /// Tài liệu của tab `i`.
    fn tab_l(&self, i: usize) -> &Loi {
        self.t.cat.get(i).and_then(|c| c.as_ref()).map_or(&self.l, |c| &c.l)
    }

    /// Tài liệu mang số `so`, dù đang xem hay đang bị che.
    pub(super) fn tim_l(&mut self, so: u32) -> Option<&mut Loi> {
        if self.l.so == so {
            return Some(&mut self.l);
        }
        self.t.cat.iter_mut().flatten().map(|c| &mut c.l).find(|l| l.so == so)
    }

    /// Tab đang mở file `p`.
    pub(super) fn tab_cua(&self, p: &Path) -> Option<usize> {
        (0..self.t.cat.len()).find(|i| {
            let l = self.tab_l(*i);
            l.tl.is_some() && l.nguon.first().is_some_and(|n| crate::loi::cung_tep(n, p))
        })
    }

    /// Tên các file còn thay đổi chưa lưu.
    pub(super) fn chua_luu(&self) -> Vec<String> {
        (0..self.t.cat.len()).map(|i| self.tab_l(i)).filter(|l| l.da_doi).map(|l| l.ten()).collect()
    }

    /// Bỏ các thao tác dở trước khi rời tài liệu đang xem. False nếu chữ đang sửa không ghi được.
    fn roi(&mut self) -> bool {
        self.xong_o_sua();
        if !self.sua.is_null() {
            return false;
        }
        if self.l.che_do != CheDo::Xem {
            self.dat_che_do(CheDo::Xem);
        }
        unsafe { ReleaseCapture() };
        self.keo = None;
        self.l.keo = None;
        true
    }

    fn cat_di(&mut self, moi: Loi) -> Cat {
        let mut l = std::mem::replace(&mut self.l, moi);
        l.nghi();
        // Tiến độ của việc đang chạy không thuộc về tab này: cất theo thì lúc quay lại sẽ thấy lời nhắn cũ
        if std::mem::take(&mut self.nhan_tien_do) {
            self.loi_nhan.clear();
        }
        Cat { l, da_luu: self.da_luu.take(), lo_tt: self.lo_tt.take(), kieu_khung: self.kieu_khung, loi_nhan: std::mem::take(&mut self.loi_nhan), moi_doc: false }
    }

    /// Khung nào không thuộc riêng một file thì giữ khi đổi tab.
    fn khung_chung(&self) -> bool {
        matches!(self.kieu_khung, Khung::Tim | Khung::Hang)
    }

    pub(super) fn toi_tab(&mut self, i: usize) {
        if i == self.t.dang || i >= self.t.cat.len() || !self.roi() {
            return;
        }
        let Some(c) = self.t.cat[i].take() else { return };
        let cu = self.cat_di(c.l);
        self.l.theo(&cu.l);
        self.hien_tab(&cu.l, c.da_luu, c.lo_tt, c.kieu_khung, c.loi_nhan);
        self.t.cat[self.t.dang] = Some(cu);
        self.t.dang = i;
        self.sau_doi_tab(c.moi_doc);
    }

    fn hien_tab(&mut self, cu: &Loi, da_luu: Option<PathBuf>, lo_tt: Option<qc::ThongTinLo>, k: Khung, nhan: String) {
        // Cỡ cửa sổ có thể đã đổi trong lúc tab bị che
        let doi = (self.l.vw, self.l.vh) != (cu.vw, cu.vh);
        (self.l.vw, self.l.vh) = (cu.vw, cu.vh);
        if doi && self.l.vua {
            self.l.vua_ngang();
        }
        (self.da_luu, self.lo_tt, self.loi_nhan) = (da_luu, lo_tt, nhan);
        if !self.khung_chung() {
            // Bảng so giới hạn không được cất lại, bấm nút là có ngay
            self.kieu_khung = if k == Khung::Kiem || k == Khung::Tim || k == Khung::Hang { Khung::An } else { k };
        }
    }

    /// `moi_doc`: tab vừa có trang OCR xong lúc bị che, nên mở luôn chỗ cần soát đầu tiên.
    fn sau_doi_tab(&mut self, moi_doc: bool) {
        let q = self.l.tim_chu.clone();
        dat_chu(self.tim, &q);
        if self.kieu_khung == Khung::Lo {
            self.nap_lo();
        }
        let soat = self.kieu_khung == Khung::Soat;
        if soat {
            if moi_doc {
                self.l.soat_ke();
            }
            self.nap_soat();
        }
        self.xep();
        self.nap_cot(&[]);
        if self.xem_chu {
            self.nap_van();
        }
        self.cap_nhat();
        self.nhan_nen();
        let toi = if self.xem_chu { self.van } else if soat && moi_doc && self.l.soat.is_some() { self.soat[2] } else { self.xem };
        unsafe { SetFocus(toi) };
        ve_lai(self.t.h);
    }

    /// Thêm một tab trống ở cuối và chuyển sang đó. Tab đang xem còn trống thì dùng luôn.
    pub(super) fn them_tab(&mut self) -> bool {
        if self.l.tl.is_none() {
            return true;
        }
        if !self.roi() {
            return false;
        }
        let bao = self.chinh as usize;
        let moi = self.l.tab_moi(move || unsafe {
            PostMessageW(bao as HWND, TIN_NEN, 0, 0);
        });
        let cu = self.cat_di(moi);
        self.t.cat[self.t.dang] = Some(cu);
        self.t.cat.push(None);
        self.t.dang = self.t.cat.len() - 1;
        if !self.khung_chung() {
            self.kieu_khung = Khung::An;
        }
        true
    }

    /// Bỏ tab vừa thêm mà không mở được file, về lại tài liệu số `cu`.
    pub(super) fn bo_tab_moi(&mut self, cu: u32) {
        let moi = self.t.dang;
        if let Some(i) = (0..self.t.cat.len()).find(|i| self.tab_l(*i).so == cu) {
            self.toi_tab(i);
            self.t.cat.remove(moi);
            ve_lai(self.t.h);
        }
    }

    /// Bỏ tab `i`, không hỏi.
    pub(super) fn bo_tab(&mut self, i: usize) {
        let so = self.tab_l(i).so;
        if self.ocr.ban && self.ocr_so == so {
            self.ocr.huy();
        }
        if i != self.t.dang {
            self.t.cat.remove(i);
            self.t.dang -= (i < self.t.dang) as usize;
            return ve_lai(self.t.h);
        }
        self.dong_o_sua();
        if self.l.che_do != CheDo::Xem {
            self.dat_che_do(CheDo::Xem);
        }
        let mut moi_doc = false;
        if self.t.cat.len() == 1 {
            let bao = self.chinh as usize;
            let moi = self.l.tab_moi(move || unsafe {
                PostMessageW(bao as HWND, TIN_NEN, 0, 0);
            });
            self.cat_di(moi);
            self.xem_chu = false;
            if !self.khung_chung() {
                self.kieu_khung = Khung::An;
            }
        } else {
            let ke = if i + 1 < self.t.cat.len() { i + 1 } else { i - 1 };
            let Some(c) = self.t.cat[ke].take() else { return };
            let cu = self.cat_di(c.l);
            self.l.theo(&cu.l);
            self.hien_tab(&cu.l, c.da_luu, c.lo_tt, c.kieu_khung, c.loi_nhan);
            moi_doc = c.moi_doc;
            self.t.cat.remove(i);
            self.t.dang = if ke > i { i } else { ke };
        }
        self.sau_doi_tab(moi_doc);
    }

    // ---- Vẽ và bấm ----

    pub(super) fn cao_hang(&self) -> i32 {
        if self.l.tl.is_some() || self.t.cat.len() > 1 { self.px(CAO_HANG) } else { 0 }
    }

    fn xep_tab(&mut self) {
        let p = |n| self.px(n);
        let rong = vung(self.t.h).0;
        let r: Vec<i32> = (0..self.t.cat.len()).map(|i| (self.rong_chu(&ten_tep(self.tab_l(i)), self.font) + p(46)).clamp(p(90), p(260))).collect();
        let r = chia(&r, rong - p(46), p(64));
        // Quá nhiều tab thì dời hàng sang trái cho tới khi thấy tab đang xem
        let mep: i32 = r[..=self.t.dang].iter().sum();
        let mut x = p(6) - (mep - (rong - p(46))).max(0);
        let mut o = vec![];
        for w in r {
            o.push((x, w));
            x += w;
        }
        o.push((x + p(4), p(26)));
        self.t.o = o;
    }

    fn tab_tai(&self, x: i32) -> Option<(usize, bool)> {
        let i = self.t.o.iter().position(|o| x >= o.0 && x < o.0 + o.1)?;
        Some((i, i < self.t.cat.len() && x >= self.t.o[i].0 + self.t.o[i].1 - self.px(25)))
    }

    unsafe fn ve_hang(&mut self, dc: HDC) {
        self.xep_tab();
        let p = |n| self.px(n);
        let (m, f) = (hinh::mau(), |n: i32| n as f32);
        let (rong, cao) = vung(self.t.h);
        let mut b = hinh::Bang::moi(rong, cao, m.khung);
        let n = self.t.cat.len();
        for (i, (x, w)) in self.t.o.iter().enumerate() {
            let (re, dang) = (self.t.re.is_some_and(|r| r.0 == i), i == self.t.dang);
            let (x0, x1) = (f(*x), f(x + w));
            if i == n {
                if re {
                    b.khung([x0, f(p(3)), x1, f(p(25))], f(p(4)), Some(m.re), None);
                }
                b.bieu_tuong(hinh::CONG, x0 + f(p(5)), f(p(6)), f(p(16)), false);
                continue;
            }
            if dang {
                // Đáy khung nằm ngoài hàng để tab liền với trang bên dưới
                b.khung([x0 + 0.5, f(p(3)) + 0.5, x1 - 0.5, f(cao + p(8))], f(p(5)), Some(m.xem), Some((m.vien_o, f(self.dpi) / 96.0)));
            } else if re {
                b.khung([x0 + 1.0, f(p(4)), x1 - 1.0, f(p(25))], f(p(4)), Some(m.re), None);
            }
            if self.t.re == Some((i, true)) {
                b.khung([x1 - f(p(23)), f(p(6)), x1 - f(p(5)), f(p(24))], f(p(3)), Some(m.bat), None);
            }
            b.bieu_tuong(hinh::DONG, x1 - f(p(21)), f(p(8)), f(p(14)), false);
        }
        crate::nut::dan_bang(dc, 0, 0, &b);
        let cu = SelectObject(dc, self.font);
        SetBkMode(dc, TRANSPARENT as _);
        for (i, (x, w)) in self.t.o[..n].iter().enumerate() {
            SetTextColor(dc, crate::nut::mau_gdi(if i == self.t.dang { m.chu } else { m.mo }));
            let mut o = RECT { left: x + p(11), top: p(3), right: x + w - p(25), bottom: cao };
            DrawTextW(dc, super::w(ten_tep(self.tab_l(i))).as_ptr(), -1, &mut o, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        }
        SelectObject(dc, cu);
    }

    /// Chú thích của tab dưới con trỏ: đường dẫn đủ của file.
    fn re_tab(&mut self, r: Option<(usize, bool)>) {
        if r == self.t.re {
            return;
        }
        let khac = r.map(|r| r.0) != self.t.re.map(|r| r.0);
        self.t.re = r;
        ve_lai(self.t.h);
        if let (true, Some((i, _))) = (khac, r) {
            let s = if i == self.t.cat.len() { "Mở thêm file (Ctrl+O)".into() } else { self.tab_l(i).nguon.first().map(|p| p.display().to_string()).unwrap_or_default() };
            let mut s = w(s);
            let t = TTTOOLINFOW { cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32, uFlags: TTF_IDISHWND | TTF_SUBCLASS, hwnd: self.chinh, uId: self.t.h as usize, lpszText: s.as_mut_ptr(), ..unsafe { std::mem::zeroed() } };
            unsafe {
                SendMessageW(self.chu_thich, TTM_POP, 0, 0);
                SendMessageW(self.chu_thich, TTM_UPDATETIPTEXTW, 0, &t as *const _ as LPARAM);
            }
        }
    }
}

/// Đóng tab `i`; còn thay đổi chưa lưu thì hỏi.
pub(super) fn dong_tab(i: usize) {
    let Some(a) = app() else { return };
    if i >= a.t.cat.len() || a.tab_l(i).tl.is_none() {
        return;
    }
    let l = a.tab_l(i);
    let so = l.so;
    if l.da_doi && hop_bao(&format!("{} có thay đổi chưa lưu. Đóng và bỏ các thay đổi này?", l.ten()), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) != IDYES {
        return;
    }
    // Trong lúc hộp hỏi hiện, thứ tự tab có thể đã đổi
    let Some(a) = app() else { return };
    if let Some(i) = (0..a.t.cat.len()).find(|i| a.tab_l(*i).so == so) {
        a.bo_tab(i);
    }
}

pub(super) unsafe extern "system" fn tt_tep(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, wp, lp) };
    match m {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            a.ve_hang(dc);
            EndPaint(h, &p);
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            a.re_tab(a.tab_tai(vi_tri(lp).0));
        }
        WM_MOUSELEAVE => a.re_tab(None),
        WM_LBUTTONDOWN => match a.tab_tai(vi_tri(lp).0) {
            Some((i, _)) if i == a.t.cat.len() => {
                PostMessageW(a.chinh, WM_COMMAND, MO, 0);
            }
            Some((i, false)) => a.toi_tab(i),
            _ => {}
        },
        // Đóng khi nhả chuột, để lỡ tay còn kéo ra ngoài được
        WM_LBUTTONUP | WM_MBUTTONUP => {
            if let Some((i, dong)) = a.tab_tai(vi_tri(lp).0) {
                if dong || m == WM_MBUTTONUP {
                    dong_tab(i);
                }
            }
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn chia_be_rong_tab() {
        assert_eq!(chia(&[100, 200], 400, 64), [100, 200]);
        assert_eq!(chia(&[100, 200, 260], 400, 64), [100, 150, 150]);
        assert_eq!(chia(&[260; 10], 300, 64), [64; 10]);
    }
}
