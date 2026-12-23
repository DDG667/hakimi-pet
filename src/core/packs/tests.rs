use super::*;
use crate::core::config::ai_memory_path_for_pack;
use crate::core::i18n::Language;
use crate::core::mood::{Mood, ALL_MOODS};
use image::{ImageFormat, Rgba, RgbaImage};
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

fn make_temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "{prefix}-{}-{:08x}",
        std::process::id(),
        fastrand::u32(..)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn encode_test_png(w: u32, h: u32, color: [u8; 4]) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, Rgba(color));
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

fn write_minimal_valid_pack(dir: &Path, id: &str, include_sprites: bool) {
    fs::create_dir_all(dir).unwrap();
    let sprites_line = "sprites_dir = \"sprites\"\n";
    fs::write(
        dir.join("pack.toml"),
        format!(
            "schema_version = 1\nid = \"{id}\"\nname = \"Test {id}\"\nauthor = \"tester\"\nversion = \"0.1.0\"\ndescription = \"test pack\"\npersona = \"persona.md\"\nquips = \"quips.toml\"\n{sprites_line}recommended_size = 260\n"
        ),
    )
    .unwrap();
    fs::write(
        dir.join("persona.md"),
        "## zh-CN\n你是测试小猫。\n\n## en\nYou are a test kitty.\n",
    )
    .unwrap();
    fs::write(
        dir.join("quips.toml"),
        "[zh-CN]\nwelcome = \"你好，测试包！\"\n[[zh-CN.poke]]\nmood = \"sparkle\"\ntext = \"戳到啦 #{streak}\"\n\n[en]\nwelcome = \"Hello from test pack!\"\n",
    )
    .unwrap();
    if include_sprites {
        let sdir = dir.join("sprites");
        fs::create_dir_all(&sdir).unwrap();
        fs::write(
            sdir.join("wink.png"),
            encode_test_png(64, 64, [255, 0, 0, 255]),
        )
        .unwrap();
    }
}

#[test]
fn packs_builtin_hakimi_integrity() {
    let builtin = load_builtin_pack();
    assert!(builtin.is_builtin);
    assert_eq!(builtin.id(), DEFAULT_PACK_ID);
    assert_eq!(builtin.manifest.schema_version, CURRENT_PACK_SCHEMA_VERSION);

    for lang in [Language::ZhCn, Language::ZhTw, Language::En, Language::Ja] {
        let p = builtin.persona_for_lang(lang);
        assert!(!p.trim().is_empty(), "empty builtin persona for {lang:?}");
    }

    let mut total_sprites = 0usize;
    for mood in ALL_MOODS {
        let list = builtin.sprites_for_mood(mood);
        assert!(!list.is_empty(), "missing builtin sprite for {mood:?}");
        total_sprites += list.len();
    }
    assert!(total_sprites >= 21);

    // Built-in pack returns None for overrides so i18n rich dialogue handles it
    assert_eq!(builtin.welcome_override(Language::ZhCn), None);
    assert_eq!(
        builtin.poke_override(Language::ZhCn, 1, 1, false, None, None),
        None
    );
}

#[test]
fn packs_valid_partial_override_and_text_only_fallback() {
    let root = make_temp_dir("hakimi-packs-partial");

    // 1. Text-only pack with missing sprites_dir -> allowed with warning, all sprites fallback
    let text_only = root.join("text_only");
    write_minimal_valid_pack(&text_only, "text_only", false);
    let report = validate_pack_dir(&text_only).expect("text-only pack should validate");
    assert_eq!(report.custom_sprite_moods, 0);
    assert!(!report.warnings.is_empty());

    let (loaded_text, _) =
        load_external_pack_from_dir(&text_only, Some("text_only")).expect("load text-only");
    assert_eq!(
        loaded_text.persona_for_lang(Language::ZhCn),
        "你是测试小猫。"
    );
    assert_eq!(
        loaded_text.persona_for_lang(Language::En),
        "You are a test kitty."
    );
    assert_eq!(
        loaded_text.welcome_override(Language::ZhCn),
        Some("你好，测试包！")
    );
    // Missing quip category falls back (returns None -> i18n)
    assert_eq!(loaded_text.pomo_done_override(Language::ZhCn), None);
    let (poke_mood, poke_txt) = loaded_text
        .poke_override(Language::ZhCn, 2, 5, false, None, None)
        .expect("poke override");
    assert_eq!(poke_mood, Mood::Sparkle);
    assert_eq!(poke_txt, "戳到啦 #2");
    assert!(matches!(
        loaded_text.sprites_for_mood(Mood::Wink)[0],
        PackSpriteSource::Embedded(_)
    ));

    // 2. Partial sprite override: wink overridden, stare falls back to embedded hakimi
    let partial = root.join("partial_cat");
    write_minimal_valid_pack(&partial, "partial_cat", true);
    let (loaded_partial, warnings) =
        load_external_pack_from_dir(&partial, Some("partial_cat")).expect("load partial");
    assert_eq!(loaded_partial.custom_sprite_moods(), 1);
    assert!(!warnings.is_empty());
    assert!(matches!(
        loaded_partial.sprites_for_mood(Mood::Wink)[0],
        PackSpriteSource::External(_)
    ));
    assert!(matches!(
        loaded_partial.sprites_for_mood(Mood::Stare)[0],
        PackSpriteSource::Embedded(_)
    ));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn packs_reject_bad_ids_traversal_and_reserved_hakimi() {
    for bad in ["", "Hakimi", "a/b", "..", "my pack", "con", "nul", "a\\b"] {
        assert!(
            validate_pack_id(bad).is_err(),
            "expected invalid id: {bad:?}"
        );
    }
    assert!(validate_pack_id("my_cat-2").is_ok());

    for bad_path in ["../secret", "/etc/passwd", "a/../../b", "C:\\x", "a\\b", ""] {
        assert!(
            validate_relative_subpath(bad_path).is_err(),
            "expected invalid subpath: {bad_path:?}"
        );
    }

    let root = make_temp_dir("hakimi-packs-sec");

    // External pack using reserved id "hakimi" must be rejected
    let reserved = root.join("hakimi");
    write_minimal_valid_pack(&reserved, "hakimi", false);
    assert!(validate_pack_dir(&reserved).is_err());

    // Path traversal inside pack.toml
    let trav = root.join("trav_pack");
    fs::create_dir_all(&trav).unwrap();
    fs::write(
        trav.join("pack.toml"),
        "schema_version = 1\nid = \"trav_pack\"\nname = \"Evil\"\npersona = \"../secret.md\"\n",
    )
    .unwrap();
    assert!(validate_pack_dir(&trav).is_err());

    // Symlink attack (Unix)
    #[cfg(unix)]
    {
        let sym_pack = root.join("sym_pack");
        write_minimal_valid_pack(&sym_pack, "sym_pack", true);
        let outside = root.join("outside.png");
        fs::write(&outside, encode_test_png(32, 32, [0, 255, 0, 255])).unwrap();
        let sym_target = sym_pack.join("sprites").join("stare.png");
        std::os::unix::fs::symlink(&outside, &sym_target).unwrap();
        let errs = validate_pack_dir(&sym_pack).unwrap_err();
        assert!(
            errs.iter().any(|e| e.contains("symlink")),
            "expected symlink error, got: {errs:?}"
        );

        let sym_root = root.join("sym_root");
        std::os::unix::fs::symlink(&sym_pack, &sym_root).unwrap();
        assert!(validate_pack_dir(&sym_root).is_err());
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn packs_reject_bad_magic_oversized_file_and_oversized_dims() {
    let root = make_temp_dir("hakimi-packs-png");

    // 1. Bad PNG magic
    let bad_magic = root.join("bad_magic");
    write_minimal_valid_pack(&bad_magic, "bad_magic", true);
    fs::write(
        bad_magic.join("sprites").join("wink.png"),
        b"not a real png file at all 1234567890",
    )
    .unwrap();
    assert!(validate_pack_dir(&bad_magic).is_err());

    // 2. Oversized PNG file (> 2 MiB)
    let big_file = root.join("big_file");
    write_minimal_valid_pack(&big_file, "big_file", true);
    let mut inflated = encode_test_png(32, 32, [10, 20, 30, 255]);
    inflated.resize((MAX_PACK_PNG_BYTES as usize) + 128, 0);
    fs::write(big_file.join("sprites").join("wink.png"), inflated).unwrap();
    assert!(validate_pack_dir(&big_file).is_err());

    // 3. Oversized dimensions (1200x1200 > 1024x1024)
    let big_dim = root.join("big_dim");
    write_minimal_valid_pack(&big_dim, "big_dim", true);
    fs::write(
        big_dim.join("sprites").join("wink.png"),
        encode_test_png(1200, 1200, [10, 20, 30, 255]),
    )
    .unwrap();
    assert!(validate_pack_dir(&big_dim).is_err());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn packs_atomic_reload_and_deleted_fallback() {
    let root = make_temp_dir("hakimi-packs-reload");
    let good = root.join("alpha_cat");
    write_minimal_valid_pack(&good, "alpha_cat", true);

    // Use an isolated slot/revision so parallel AI memory tests are never perturbed.
    let slot = RwLock::new(Arc::new(load_builtin_pack()));
    let rev = AtomicU64::new(1);

    let (activated, _) = load_and_activate_pack_in_slot(&slot, &rev, &root, "alpha_cat")
        .expect("activate alpha_cat");
    assert_eq!(activated.id(), "alpha_cat");
    assert_eq!(slot.read().unwrap().id(), "alpha_cat");
    let rev1 = rev.load(Ordering::Acquire);

    // Failed switch leaves previous active pack untouched
    assert!(load_and_activate_pack_in_slot(&slot, &rev, &root, "does_not_exist").is_err());
    assert_eq!(slot.read().unwrap().id(), "alpha_cat");
    assert_eq!(rev.load(Ordering::Acquire), rev1);

    // Reloading a deleted pack falls back cleanly to built-in hakimi with warning
    let (fallback, warn) = reload_active_pack_in_slot(&slot, &rev, &root, "missing_pack");
    assert_eq!(fallback.id(), DEFAULT_PACK_ID);
    assert!(warn.is_some());
    assert_eq!(slot.read().unwrap().id(), DEFAULT_PACK_ID);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn packs_memory_path_isolation_and_legacy_hakimi_compat() {
    let legacy = ai_memory_path_for_pack("hakimi", "ambient");
    assert!(
        !legacy.to_string_lossy().contains("memories"),
        "default hakimi pack must stay on legacy path: {}",
        legacy.display()
    );
    let custom = ai_memory_path_for_pack("my-cat", "ambient");
    let custom_s = custom.to_string_lossy();
    assert!(
        custom_s.contains("memories") && custom_s.contains("my-cat"),
        "custom pack memory must be isolated: {custom_s}"
    );
    assert_ne!(legacy, custom);
}

fn build_test_zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    use flate2::write::DeflateEncoder;
    use flate2::{Compression, Crc};
    use std::io::Write;

    let mut out = Vec::new();
    let mut cd = Vec::new();

    for &(name, data, deflate) in entries {
        let local_off = out.len() as u32;
        let mut crc_h = Crc::new();
        crc_h.update(data);
        let crc = crc_h.sum();

        let (method, payload): (u16, Vec<u8>) = if deflate {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(data).unwrap();
            (8, enc.finish().unwrap())
        } else {
            (0, data.to_vec())
        };

        let name_b = name.as_bytes();
        // Local file header
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(&payload);

        // Central directory header
        cd.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&method.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&local_off.to_le_bytes());
        cd.extend_from_slice(name_b);
    }

    let cd_off = out.len() as u32;
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn packs_import_zip_supports_root_nested_and_rejects_unsafe() {
    let root = make_temp_dir("zip_import");
    let packs_root = root.join("packs");

    let valid_toml = br#"
schema_version = 1
id = "zip_cat"
name = "Zip Cat"
version = "1.0.0"
"#;

    // 1. Deflated pack inside a single top-level folder
    let nested_zip = root.join("nested.zip");
    fs::write(
        &nested_zip,
        build_test_zip(&[
            ("zip_cat/pack.toml", valid_toml, true),
            ("zip_cat/persona.md", b"# zh-CN\nZip persona\n", false),
        ]),
    )
    .unwrap();
    let imported = import_pack_from_zip_in(&nested_zip, &packs_root).unwrap();
    assert_eq!(imported.id, "zip_cat");
    assert!(packs_root.join("zip_cat/pack.toml").is_file());

    // 2. Zip-slip traversal rejected
    let evil_zip = root.join("evil.zip");
    fs::write(
        &evil_zip,
        build_test_zip(&[("../escape.toml", valid_toml, false)]),
    )
    .unwrap();
    assert!(import_pack_from_zip_in(&evil_zip, &packs_root).is_err());

    // 3. Reserved default id "hakimi" rejected
    let reserved_zip = root.join("reserved.zip");
    fs::write(
        &reserved_zip,
        build_test_zip(&[(
            "pack.toml",
            br#"schema_version = 1
id = "hakimi"
name = "Fake"
"#,
            false,
        )]),
    )
    .unwrap();
    assert!(import_pack_from_zip_in(&reserved_zip, &packs_root).is_err());

    // 4. Missing pack.toml rejected
    let empty_zip = root.join("empty.zip");
    fs::write(&empty_zip, build_test_zip(&[("readme.txt", b"hi", false)])).unwrap();
    assert!(import_pack_from_zip_in(&empty_zip, &packs_root).is_err());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn packs_import_zip_rejects_lying_uncomp_size_over_quota() {
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;

    let root = make_temp_dir("zip_quota_bypass");
    let packs_root = root.join("packs");

    let chunk = vec![0u8; 13 * 1024 * 1024];
    let mut out = Vec::new();
    let mut cd = Vec::new();

    for name in ["a.bin", "b.bin"] {
        let local_off = out.len() as u32;
        let mut crc_h = flate2::Crc::new();
        crc_h.update(&chunk);
        let crc = crc_h.sum();

        let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
        enc.write_all(&chunk).unwrap();
        let payload = enc.finish().unwrap();
        let name_b = name.as_bytes();

        // Local header lies: uncomp_size = 0.
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(&payload);

        // Central directory lies: uncomp_size = 0.
        cd.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&8u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&local_off.to_le_bytes());
        cd.extend_from_slice(name_b);
    }

    let cd_off = out.len() as u32;
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    let bomb_zip = root.join("bomb.zip");
    fs::write(&bomb_zip, out).unwrap();
    let err = import_pack_from_zip_in(&bomb_zip, &packs_root).unwrap_err();
    assert!(err.contains("24 MiB"), "expected quota error, got: {err}");

    let _ = fs::remove_dir_all(&root);
}
