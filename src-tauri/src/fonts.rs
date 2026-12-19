use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontInfo {
    pub id: String,
    pub name: String,
    pub family: String,
    pub category: String,
    pub license: String,
    pub path: String,
    pub is_custom: bool,
}

pub fn custom_fonts_dir() -> PathBuf {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("CutRoom")
        .join("fonts");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Discovers both open-source SIL OFL fonts in `%LOCALAPPDATA%\CutRoom\fonts`
/// AND high-quality Chinese/English system fonts in `C:\Windows\Fonts`.
pub fn discover_fonts() -> Vec<FontInfo> {
    let mut fonts: Vec<FontInfo> = Vec::new();
    let custom_dir = custom_fonts_dir();

    // 1. Curated open-source SIL OFL fonts inside CutRoom/fonts
    let ofl_meta: &[(&str, &str, &str, &str)] = &[
        ("SmileySans", "得意黑 (Smiley Sans)", "Smiley Sans", "创意科普"),
        ("LXGWWenKai", "霞鹜文楷 (LXGW WenKai)", "LXGW WenKai", "手写温润"),
        ("ZCOOLKuaiLe", "站酷快乐体 (ZCOOL KuaiLe)", "ZCOOL KuaiLe", "综艺趣味"),
        ("ZCOOLQingKeHuangYou", "站酷庆科黄油体", "ZCOOL QingKe HuangYou", "醒目封面"),
        ("ZCOOLXiaoWei", "站酷小薇LOGO体", "ZCOOL XiaoWei", "优雅标题"),
        ("MaShanZheng", "马善政毛笔楷书", "Ma Shan Zheng", "国风书法"),
        ("ZhiMangXing", "钟齐志莽行书 (Zhi Mang Xing)", "Zhi Mang Xing", "国风书法"),
        ("JetBrainsMono", "JetBrains Mono", "JetBrains Mono", "代码科技"),
    ];

    if let Ok(entries) = std::fs::read_dir(&custom_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| {
                matches!(
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_ascii_lowercase())
                        .as_deref(),
                    Some("ttf" | "otf" | "ttc")
                )
            })
            .collect();
        files.sort();

        for p in files {
            let fname = p
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "CustomFont".into());
            let matched = ofl_meta
                .iter()
                .find(|(prefix, _, _, _)| fname.to_ascii_lowercase().contains(&prefix.to_ascii_lowercase()));

            let (name, family, category) = if let Some((_, n, fam, cat)) = matched {
                ((*n).to_string(), (*fam).to_string(), (*cat).to_string())
            } else {
                (fname.clone(), fname.clone(), "自定义字体".to_string())
            };

            fonts.push(FontInfo {
                id: format!("ofl_{}", fname.to_ascii_lowercase().replace(' ', "_")),
                name,
                family,
                category,
                license: "SIL OFL 1.1 免费商用".into(),
                path: p.to_string_lossy().to_string(),
                is_custom: true,
            });
        }
    }

    // 2. Curated Windows 11 built-in Chinese & English fonts
    let sys_candidates: &[(&str, &str, &str, &str, &str)] = &[
        ("sys_msyhbd", "微软雅黑 Bold", "Microsoft YaHei", "现代黑体", r"C:\Windows\Fonts\msyhbd.ttc"),
        ("sys_noto_sans_sc", "思源黑体 Bold (Noto Sans SC)", "Noto Sans SC", "现代黑体", r"C:\Windows\Fonts\Noto Sans SC Bold (TrueType).otf"),
        ("sys_source_han_serif", "思源宋体特粗 (Source Han Serif)", "Source Han Serif SC", "电影衬线", r"C:\Windows\Fonts\Source Han Serif SC Heavy (TrueType).ttf"),
        ("sys_noto_serif_sc", "思源宋体 (Noto Serif SC)", "Noto Serif SC", "电影衬线", r"C:\Windows\Fonts\NotoSerifSC-VF.ttf"),
        ("sys_simhei", "中易黑体 (SimHei)", "SimHei", "醒目黑体", r"C:\Windows\Fonts\simhei.ttf"),
        ("sys_simkai", "楷体 (KaiTi)", "KaiTi", "人文楷书", r"C:\Windows\Fonts\simkai.ttf"),
        ("sys_simfang", "仿宋 (FangSong)", "FangSong", "人文衬线", r"C:\Windows\Fonts\simfang.ttf"),
        ("sys_dengb", "等线 Bold (DengXian)", "DengXian", "现代黑体", r"C:\Windows\Fonts\Dengb.ttf"),
        ("sys_simsun", "宋体 (SimSun)", "SimSun", "经典衬线", r"C:\Windows\Fonts\simsun.ttc"),
        ("sys_impact", "Impact 封面大字", "Impact", "醒目英文", r"C:\Windows\Fonts\impact.ttf"),
        ("sys_georgia", "Georgia Bold", "Georgia", "电影英文", r"C:\Windows\Fonts\georgiab.ttf"),
        ("sys_consolas", "Consolas Bold", "Consolas", "代码科技", r"C:\Windows\Fonts\consolab.ttf"),
        ("sys_arialbd", "Arial Bold", "Arial", "现代英文", r"C:\Windows\Fonts\arialbd.ttf"),
    ];

    for &(id, name, family, category, path) in sys_candidates {
        if Path::new(path).exists() {
            fonts.push(FontInfo {
                id: id.into(),
                name: name.into(),
                family: family.into(),
                category: category.into(),
                license: "系统内置".into(),
                path: path.into(),
                is_custom: false,
            });
        }
    }

    fonts
}

pub fn resolve_font<'a>(fonts: &'a [FontInfo], font_ref: Option<&str>) -> Option<&'a FontInfo> {
    if let Some(r) = font_ref {
        let q = r.trim();
        if !q.is_empty() {
            if let Some(hit) = fonts.iter().find(|f| {
                f.id.eq_ignore_ascii_case(q)
                    || f.family.eq_ignore_ascii_case(q)
                    || f.name.eq_ignore_ascii_case(q)
            }) {
                return Some(hit);
            }
            let ql = q.to_ascii_lowercase();
            if let Some(hit) = fonts.iter().find(|f| {
                f.id.to_ascii_lowercase().contains(&ql)
                    || f.family.to_ascii_lowercase().contains(&ql)
                    || f.name.to_ascii_lowercase().contains(&ql)
            }) {
                return Some(hit);
            }
        }
    }
    fonts
        .iter()
        .find(|f| f.id == "sys_msyhbd")
        .or_else(|| fonts.first())
}
