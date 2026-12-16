use bitraster::prefs::{Preferences, Store, Values, DOCS};
use std::fs;
fn style(w: usize) -> Values {
    let mut m = Values::default();
    m.set("view", 0);
    m.set("step", 3);
    m.set("columns", w);
    m.set("zoom", 7);
    m.set("unit", 2);
    m.set("invert", true);
    m.set("grid", false);
    m.set("lsb", true);
    m
}
#[test]
fn defaults_and_last() {
    let mut p = Preferences::default();
    assert_eq!(p.global.open_style().mode, 4);
    p.global.set("last", style(1048577).encode());
    let f = p.global.open_style();
    assert_eq!(f.mode, 0);
    assert_eq!(f.width, 1048577);
    assert!(!f.grid && f.invert && f.lsb);
    assert_eq!(f.save().display(), f);
    p.global.set("preset", style(512).encode());
    p.global.set("pinned", true);
    assert_eq!(p.global.open_style().width, 512);
    p.global.set("pinned", false);
    assert_eq!(p.global.open_style().width, 1048577);
}
#[test]
fn versioned_document() {
    let mut p = Preferences::default();
    p.remember("alpha", "8192-1", style(1048576));
    p.remember("beta", "8192-1", style(256));
    assert!(p.lookup("alpha", "8192-2").is_none());
    assert!(p.lookup("alpha", "4096-1").is_none());
    assert_eq!(
        p.lookup("alpha", "8192-1").unwrap().display().width,
        1048576
    );
    assert_eq!(p.lookup("beta", "8192-1").unwrap().display().width, 256);
    p.remember("alpha", "8192-2", style(129));
    assert!(p.lookup("alpha", "8192-1").is_none());
    let copy = Preferences::parse(&p.encode()).unwrap();
    assert_eq!(copy.lookup("alpha", "8192-2").unwrap().display().width, 129);
}
#[test]
fn unicode_and_nested_values() {
    let mut p = Preferences::default();
    let a = "D:\\中文 文件夹\\采集_測試%20.bin";
    let mut v = style(4097);
    let m = "1 中文书签%0A\n2 第二个\t书签\r\n3 [file]\n4 %25%0D";
    v.set("marks", m);
    v.set(
        "fields",
        "计数|32|16|U|BE|1|0||\n温度|48|16|Q8|BE|1|0|°C|\n",
    );
    p.touch(a);
    p.remember(a, "221-3", v.clone());
    p.global.set("search", v.encode());
    let s = p.encode();
    assert_eq!(Preferences::parse(&s).unwrap(), p);
    let p = Preferences::parse(&s).unwrap();
    assert_eq!(p.global.child("search").get("marks"), Some(m));
    assert_eq!(p.recent[0], a);
}
#[test]
fn pruning_and_privacy() {
    let mut p = Preferences::default();
    for i in 0..(DOCS + 11) {
        let s = i.to_string();
        p.touch(&s);
        p.remember(&s, "rev", style(i + 128));
    }
    assert_eq!(p.recent.len(), 10);
    assert!(p.lookup("10", "rev").is_none());
    assert!(p.lookup("11", "rev").is_some());
    p.touch("33");
    p.touch("33");
    assert_eq!(p.recent[0], "33");
    assert_eq!(p.recent[1], "34");
    p.global.set("param.search", "secret");
    p.global.set("search", "secret");
    p.global.set("resume", true);
    p.global.set("size", "1000 700 0");
    for k in ["params", "recent", "window", "remember"] {
        p.global.set(k, false);
    }
    p.privacy();
    let s = p.encode();
    assert!(!s.contains("secret") && !s.contains("[file]") && !s.contains("1000 700"));
    assert!(p.recent.is_empty() && !p.global.flag("resume", true));
    assert!(p.lookup("11", "rev").is_none());
}
#[test]
fn malformed_input() {
    let m = Values::parse("step\t0\ncolumns\t-5\nunit\t66\nzoom\t90\nview\tq\n");
    let v = m.display();
    assert_eq!(
        (v.stride, v.width, v.unit, v.zoom, v.mode),
        (1, 128, 0, 3, 4)
    );
    let mut m = Values::default();
    m.set("step", i64::MAX);
    m.set("columns", 2048);
    assert_eq!(m.display().stride, 1);
    assert!(Preferences::parse("BitRasterPreferences/2\n[global]\n[recent]\n").is_err());
    assert!(Preferences::parse("BitRasterPreferences/1\n[global]\n").is_err());
    let m = Preferences::default();
    assert_eq!(Preferences::parse(&m.encode()).unwrap(), m);
}
#[test]
fn row_alignment_and_bounds() {
    let mut v = Values::default();
    v.set("origin", 139);
    v.set("top", 139 + 512 * 3 + 2);
    v.set("cursor", i64::MAX);
    assert_eq!(v.valid_location(65536, 512), (139, 1675, Some(1675)));
    assert_eq!(v.valid_location(512, 512), (139, 139, Some(139)));
    assert_eq!(v.valid_location(88, 512), (0, 0, Some(0)));
    assert_eq!(v.valid_location(0, 512), (0, 0, None));
}
#[test]
fn local_file_replacement_and_corruption() {
    let root = std::env::temp_dir().join(format!(
        "bitraster-prefs-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let file = root.join("settings.v1");
    let mut s = Store::load(&file);
    s.prefs.global.set("group", false);
    assert!(s.flush().unwrap());
    assert!(!s.flush().unwrap());
    s.prefs.remember("D:/data", "42", style(1024));
    assert!(s.flush().unwrap());
    let t = Store::load(&file);
    assert_eq!(s.prefs, t.prefs);
    fs::write(&file, "broken").unwrap();
    let mut t = Store::load(&file);
    assert!(t.warning.is_some());
    assert!(t.flush().unwrap());
    assert_eq!(
        fs::read_to_string(file.with_extension("invalid")).unwrap(),
        "broken"
    );
    assert!(Store::load(&file).warning.is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn migrate_last_portable_display_once() {
    let dir = std::env::temp_dir().join(format!("br-portable-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let json = dir.join("view.json");
    let dest = dir.join("settings.v1");
    let source = r#"{"width": 1048577, "scale": 8, "mode": "Bitmap", "lsb": 1, "invert": 0}"#;
    fs::write(&json, source).unwrap();
    let mut s = Store::load(&dest);
    let v = s.prefs.global.open_style();
    assert_eq!(
        (v.width, v.zoom, v.mode, v.lsb, v.invert),
        (1048577, 5, 0, true, false)
    );
    s.prefs.global.set("last", style(512).encode());
    s.flush().unwrap();
    assert_eq!(Store::load(&dest).prefs.global.open_style().width, 512);
    assert_eq!(fs::read_to_string(&json).unwrap(), source);
    fs::remove_file(dest).unwrap();
    fs::remove_file(json).unwrap();
    fs::remove_dir(dir).unwrap();
}
