use std::collections::BTreeMap;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct OcrLine {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct OcrResult {
    pub lang: String,
    pub lines: Vec<OcrLine>,
    pub full_text: String,
}

fn available_langs() -> Vec<String> {
    let Ok(out) = Command::new("tesseract").arg("--list-langs").output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

pub fn run_ocr(image_path: &str) -> Result<OcrResult, String> {
    let langs = available_langs();
    if langs.is_empty() {
        return Err(
            "Chưa cài Tesseract OCR. Chạy lệnh: sudo apt install -y tesseract-ocr tesseract-ocr-vie"
                .to_string(),
        );
    }

    let lang = if langs.iter().any(|l| l == "vie") {
        "vie+eng"
    } else if langs.iter().any(|l| l == "eng") {
        "eng"
    } else {
        langs[0].as_str()
    };

    let output = Command::new("tesseract")
        .args([image_path, "stdout", "-l", lang, "--psm", "6", "tsv"])
        .output()
        .map_err(|e| format!("Không chạy được tesseract: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("Tesseract OCR lỗi: {err}"));
    }

    let tsv = String::from_utf8_lossy(&output.stdout);
    let lines = parse_tsv_lines(&tsv);
    let full_text = lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    Ok(OcrResult {
        lang: if lang == "vie+eng" {
            "vi-VN".to_string()
        } else {
            lang.to_string()
        },
        lines,
        full_text,
    })
}

fn parse_tsv_lines(tsv: &str) -> Vec<OcrLine> {
    // Group words by (page, block, par, line)
    let mut grouped: BTreeMap<(i32, i32, i32, i32), (f32, f32, f32, f32, Vec<String>)> =
        BTreeMap::new();

    for raw_line in tsv.lines().skip(1) {
        let cols: Vec<&str> = raw_line.split('\t').collect();
        if cols.len() < 12 {
            continue;
        }
        let level: i32 = cols[0].parse().unwrap_or(0);
        if level != 5 {
            continue; // word level only
        }
        let word = cols[11].trim();
        if word.is_empty() {
            continue;
        }
        let page: i32 = cols[1].parse().unwrap_or(0);
        let block: i32 = cols[2].parse().unwrap_or(0);
        let par: i32 = cols[3].parse().unwrap_or(0);
        let line: i32 = cols[4].parse().unwrap_or(0);
        let left: f32 = cols[6].parse().unwrap_or(0.0);
        let top: f32 = cols[7].parse().unwrap_or(0.0);
        let width: f32 = cols[8].parse().unwrap_or(0.0);
        let height: f32 = cols[9].parse().unwrap_or(0.0);
        let right = left + width;
        let bottom = top + height;

        grouped
            .entry((page, block, par, line))
            .and_modify(|e| {
                e.0 = e.0.min(left);
                e.1 = e.1.min(top);
                e.2 = e.2.max(right);
                e.3 = e.3.max(bottom);
                e.4.push(word.to_string());
            })
            .or_insert_with(|| (left, top, right, bottom, vec![word.to_string()]));
    }

    grouped
        .into_values()
        .map(|(min_x, min_y, max_x, max_y, words)| OcrLine {
            x: min_x,
            y: min_y,
            w: (max_x - min_x).max(4.0),
            h: (max_y - min_y).max(4.0),
            text: words.join(" "),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tesseract_tsv_into_lines() {
        let sample = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
                      5\t1\t1\t1\t1\t1\t10\t20\t30\t12\t95\tXin\n\
                      5\t1\t1\t1\t1\t2\t45\t20\t40\t12\t95\tchào\n\
                      5\t1\t1\t1\t2\t1\t10\t40\t50\t14\t92\tUbuntu\n";
        let lines = parse_tsv_lines(sample);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Xin chào");
        assert_eq!(lines[0].x, 10.0);
        assert_eq!(lines[0].w, 75.0);
        assert_eq!(lines[1].text, "Ubuntu");
    }
}
