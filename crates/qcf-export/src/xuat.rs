use crate::bo_cuc::{noi, Chu, Khoi, KhoiBang};
use anyhow::{Context, Result};
use docx_rs::{AlignmentType, BorderType, Docx, Paragraph, Run, RunFonts, Table, TableBorders, TableBorder, TableBorderPosition, TableCell, TableRow, VMergeType, WidthType};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet};
use std::path::Path;

/// Bảng thành từng hàng, cột cách nhau bằng tab. Ô gộp chỉ ghi ở vị trí đầu.
fn bang_txt(b: &KhoiBang) -> String {
    let mut o = vec![vec![String::new(); b.cot]; b.hang];
    for x in &b.o {
        o[x.h0][x.c0] = x.dong.iter().map(|d| noi(d)).collect::<Vec<_>>().join(" ");
    }
    o.iter().map(|h| h.join("\t").trim_end().to_string() + "\n").collect()
}

pub fn thanh_txt(trang: &[Vec<Khoi>]) -> String {
    let mot = |t: &Vec<Khoi>| -> String {
        t.iter()
            .map(|k| match k {
                Khoi::Doan(d) => d.dong.iter().map(|h| h.iter().map(|m| noi(m)).collect::<Vec<_>>().join("\t") + "\n").collect(),
                Khoi::Bang(b) => bang_txt(b),
            })
            .collect()
    };
    trang.iter().map(mot).collect::<Vec<_>>().join("\n")
}

pub fn ghi_txt(p: &Path, trang: &[Vec<Khoi>]) -> Result<()> {
    std::fs::write(p, format!("\u{feff}{}", thanh_txt(trang).replace('\n', "\r\n"))).with_context(|| format!("Không ghi được {}", p.display()))
}

/// Mọi ô ghi dạng chữ, để Excel không đổi dấu thập phân, ngày hoặc số lô. Ô còn từ chưa soát thì tô vàng.
pub fn ghi_xlsx(p: &Path, trang: &[Vec<Khoi>]) -> Result<()> {
    let mut w = Workbook::new();
    let goc = Format::new().set_font_name("Arial").set_font_size(10).set_align(FormatAlign::Top);
    let vang = Color::RGB(0xFFF2A8);
    for (i, t) in trang.iter().enumerate() {
        let s = w.add_worksheet();
        s.set_name(format!("Trang {}", i + 1))?;
        let mut rong: Vec<f64> = vec![];
        let mut h = 0u32;
        for k in t {
            match k {
                Khoi::Doan(d) => {
                    let dong: Vec<&Vec<Vec<Chu>>> = d.dong.iter().collect();
                    // Đoạn nhiều dòng viết vào một ô; dòng có nhiều mảnh thì mỗi mảnh một ô
                    let ghi = |s: &mut Worksheet, c: u16, m: Vec<&Chu>| -> Result<()> {
                        let mut f = goc.clone();
                        if m.iter().any(|x| x.nghi) {
                            f = f.set_background_color(vang);
                        }
                        s.write_string_with_format(h, c, m.iter().map(|x| x.c.as_str()).collect::<Vec<_>>().join(" "), &f)?;
                        Ok(())
                    };
                    if dong.len() == 1 {
                        for (c, m) in dong[0].iter().enumerate() {
                            ghi(s, c as u16, m.iter().collect())?;
                        }
                    } else {
                        ghi(s, 0, dong.iter().flat_map(|d| d.iter().flatten()).collect())?;
                    }
                    h += 1;
                }
                Khoi::Bang(b) => {
                    for o in &b.o {
                        let chu = o.dong.iter().map(|d| noi(d)).collect::<Vec<_>>().join("\n");
                        let mut f = goc.clone().set_text_wrap();
                        if b.co_ke {
                            f = f.set_border(FormatBorder::Thin);
                        }
                        if o.dong.iter().flatten().any(|x| x.nghi) {
                            f = f.set_background_color(vang);
                        }
                        let (h0, h1, c0, c1) = (h + o.h0 as u32, h + o.h1 as u32 - 1, o.c0 as u16, o.c1 as u16 - 1);
                        if (h0, c0) == (h1, c1) {
                            s.write_string_with_format(h0, c0, &chu, &f)?;
                        } else {
                            s.merge_range(h0, c0, h1, c1, &chu, &f)?;
                        }
                    }
                    for (c, r) in b.rong.iter().enumerate() {
                        if rong.len() <= c {
                            rong.push(0.0);
                        }
                        rong[c] = rong[c].max((*r as f64 / 5.2).clamp(5.0, 60.0));
                    }
                    h += b.hang as u32 + 1;
                }
            }
        }
        for (c, r) in rong.iter().enumerate() {
            s.set_column_width(c as u16, *r)?;
        }
    }
    w.save(p).with_context(|| format!("Không ghi được {}", p.display()))
}

fn chay(d: &[Chu]) -> Vec<Run> {
    // Gộp các từ cùng trạng thái vào một đoạn chữ
    let mut ra: Vec<(String, bool)> = vec![];
    for (i, w) in d.iter().enumerate() {
        let cach = if i > 0 { " " } else { "" };
        match ra.last_mut() {
            Some(r) if r.1 == w.nghi => r.0 += &format!("{cach}{}", w.c),
            Some(r) => {
                r.0 += cach;
                ra.push((w.c.clone(), w.nghi));
            }
            None => ra.push((w.c.clone(), w.nghi)),
        }
    }
    ra.into_iter().map(|(s, n)| if n { Run::new().add_text(s).highlight("yellow") } else { Run::new().add_text(s) }).collect()
}

fn doan(d: &[Chu]) -> Paragraph {
    chay(d).into_iter().fold(Paragraph::new(), |p, r| p.add_run(r))
}

fn bang_word(b: &KhoiBang) -> Table {
    // 1 điểm = 20 đơn vị của Word; co lại cho vừa khổ A4 lề 2 cm
    let tong: f32 = b.rong.iter().sum::<f32>().max(1.0);
    let k = (9600.0 / tong).min(20.0);
    let rong: Vec<usize> = b.rong.iter().map(|r| (r * k).max(200.0) as usize).collect();
    let mut hang = vec![];
    for h in 0..b.hang {
        let mut c = 0;
        let mut o = vec![];
        while c < b.cot {
            let x = b.o.iter().find(|x| x.h0 <= h && h < x.h1 && x.c0 <= c && c < x.c1);
            let (c1, dau, cao) = x.map_or((c + 1, true, 1), |x| (x.c1.max(c + 1), x.h0 == h, x.h1 - x.h0));
            let mut t = TableCell::new().width(rong[c..c1].iter().sum(), WidthType::Dxa);
            if c1 - c > 1 {
                t = t.grid_span(c1 - c);
            }
            if cao > 1 {
                t = t.vertical_merge(if dau { VMergeType::Restart } else { VMergeType::Continue });
            }
            match x {
                Some(x) if dau && !x.dong.is_empty() => {
                    for d in &x.dong {
                        t = t.add_paragraph(doan(d));
                    }
                }
                _ => t = t.add_paragraph(Paragraph::new()),
            }
            o.push(t);
            c = c1;
        }
        hang.push(TableRow::new(o));
    }
    let t = Table::new(hang).set_grid(rong);
    if b.co_ke {
        t
    } else {
        use TableBorderPosition::*;
        let khong = [Top, Bottom, Left, Right, InsideH, InsideV].into_iter().fold(TableBorders::new(), |b, p| b.set(TableBorder::new(p).border_type(BorderType::Nil)));
        t.set_borders(khong)
    }
}

pub fn ghi_word(p: &Path, trang: &[Vec<Khoi>]) -> Result<()> {
    let f = RunFonts::new().ascii("Times New Roman").hi_ansi("Times New Roman").cs("Times New Roman");
    let mut d = Docx::new().default_fonts(f).default_size(24).page_size(11906, 16838);
    for (i, t) in trang.iter().enumerate() {
        let mut ngat = i > 0;
        for k in t {
            match k {
                Khoi::Doan(x) => {
                    let mut p = Paragraph::new();
                    if ngat {
                        p = p.page_break_before(true);
                    }
                    if x.giua {
                        p = p.align(AlignmentType::Center);
                    }
                    for (n, h) in x.dong.iter().enumerate() {
                        if n > 0 {
                            p = p.add_run(Run::new().add_text(" "));
                        }
                        for (j, m) in h.iter().enumerate() {
                            if j > 0 {
                                p = p.add_run(Run::new().add_tab());
                            }
                            p = chay(m).into_iter().fold(p, |p, r| p.add_run(r));
                        }
                    }
                    d = d.add_paragraph(p);
                }
                Khoi::Bang(b) => {
                    if ngat {
                        d = d.add_paragraph(Paragraph::new().page_break_before(true));
                    }
                    d = d.add_table(bang_word(b)).add_paragraph(Paragraph::new());
                }
            }
            ngat = false;
        }
    }
    let t = std::fs::File::create(p).with_context(|| format!("Không ghi được {}", p.display()))?;
    d.build().pack(t).context("Không ghi được file Word")?;
    Ok(())
}
