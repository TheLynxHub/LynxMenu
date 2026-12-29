use super::*;
use super::hash::sha256_reader;

#[test]
fn version_comparison_handles_prefixes_and_prerelease() {
    assert!(is_newer_version("0.1.0", "0.1.1"));
    assert!(is_newer_version("0.1.0", "v0.2.0"));
    assert!(is_newer_version("0.2.0-beta.1", "0.2.0"));
    assert!(is_newer_version("0.2.0-beta.1", "0.2.0-beta.2"));
    assert!(!is_newer_version("0.2.0", "0.2.0"));
    assert!(!is_newer_version("0.2.0", "0.1.9"));
    assert!(!is_newer_version("0.2.0", "0.2.0-rc.1"));
    assert!(!is_newer_version("0.1.0", "invalid"));
}

#[test]
fn classifies_and_splits_version_changes() {
    assert_eq!(
        compare_version_change("0.1.0", "v1.0.0"),
        (UpdateKind::Major, String::new(), "1.0.0".to_string())
    );
    assert_eq!(
        compare_version_change("0.1.0", "0.2.0"),
        (UpdateKind::Minor, "0.".to_string(), "2.0".to_string())
    );
    assert_eq!(
        compare_version_change("0.1.0", "0.1.1"),
        (UpdateKind::Patch, "0.1.".to_string(), "1".to_string())
    );
    assert_eq!(
        compare_version_change("0.2.0-beta.1", "0.2.0-beta.2"),
        (
            UpdateKind::PreRelease,
            "0.2.0-".to_string(),
            "beta.2".to_string()
        )
    );
    assert_eq!(
        compare_version_change("0.1.0", "0.2.0-rc.1"),
        (UpdateKind::PreRelease, "0.".to_string(), "2.0-rc.1".to_string())
    );
    assert_eq!(
        compare_version_change("0.2.0-beta.1", "0.2.0"),
        (UpdateKind::Patch, String::new(), "0.2.0".to_string())
    );
}

#[test]
fn builds_silent_update_args_for_installed_and_portable() {
    let user_install = installer::ExistingInstall {
        scope: installer::InstallScope::CurrentUser,
        install_dir: PathBuf::from(r"D:\Apps\LynxMenu"),
        version: Some("0.1.0".to_string()),
    };
    let (elev, args) = build_silent_update_args(
        false,
        Some(&user_install),
        false,
        Some(Path::new(r"D:\Apps\LynxMenu")),
        false,
    );
    assert!(!elev);
    assert!(args.contains(&"--no-startup".to_string()));
    assert!(args.contains(&"--no-start-menu".to_string()));
    assert!(args.contains(&r"D:\Apps\LynxMenu".to_string()));
    assert!(!args.contains(&"--portable".to_string()));

    let all_install = installer::ExistingInstall {
        scope: installer::InstallScope::AllUsers,
        install_dir: PathBuf::from(r"C:\Program Files\LynxMenu"),
        version: Some("0.1.0".to_string()),
    };
    let (elev, args) = build_silent_update_args(true, Some(&all_install), true, None, false);
    assert!(elev);
    assert!(args.contains(&"--elevated".to_string()));
    assert!(!args.contains(&"--no-startup".to_string()));
    assert!(!args.contains(&"--no-start-menu".to_string()));

    let (elev, args) =
        build_silent_update_args(false, None, false, Some(Path::new(r"E:\Portable\Lynx")), false);
    assert!(!elev);
    assert!(args.contains(&"--portable".to_string()));
    assert!(args.contains(&r"E:\Portable\Lynx".to_string()));
}

#[test]
fn parses_sha256_formats() {
    let hex = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert_eq!(parse_sha256_text(hex).as_deref(), Some(hex));
    assert_eq!(
        parse_sha256_text(&format!("sha256:{}", hex.to_uppercase())).as_deref(),
        Some(hex)
    );
    assert_eq!(
        parse_sha256_text(&format!("{hex}  LynxMenu-Setup.exe\n")).as_deref(),
        Some(hex)
    );
    assert_eq!(parse_sha256_text("not-a-hash"), None);
}

#[test]
fn sha256_matches_known_vectors() {
    let empty = sha256_reader(&mut &b""[..]).unwrap();
    assert_eq!(
        empty,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let abc = sha256_reader(&mut &b"abc"[..]).unwrap();
    assert_eq!(
        abc,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn parses_github_release_json() {
    let json = br###"{
        "tag_name": "v0.2.0",
        "html_url": "https://github.com/TheLynxHub/LynxMenu/releases/tag/v0.2.0",
        "published_at": "2026-12-20T12:00:00Z",
        "body": "## What's New\n- Faster menu\n- Fixed `bug`",
        "draft": false,
        "assets": [
            {
                "name": "LynxMenu-0.2.0-Portable.zip",
                "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Portable.zip",
                "size": 111111
            },
            {
                "name": "LynxMenu-0.2.0-Setup.exe",
                "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Setup.exe",
                "size": 123456,
                "digest": "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            },
            {
                "name": "LynxMenu-0.2.0-Setup.exe.sha256",
                "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Setup.exe.sha256"
            }
        ]
    }"###;
    let info = parse_release_json(json).unwrap();
    assert_eq!(info.version, "0.2.0");
    assert_eq!(info.published_date.as_deref(), Some("2026-12-20"));
    assert_eq!(
        info.setup_url.as_deref(),
        Some("https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Setup.exe")
    );
    assert_eq!(info.setup_size, Some(123456));
    assert_eq!(
        info.sha256.as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(
        info.sha256_url.as_deref(),
        Some("https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Setup.exe.sha256")
    );
}

#[test]
fn parses_legacy_unversioned_setup_asset_fallback() {
    let json = br###"{
        "tag_name": "v0.1.0",
        "html_url": "https://github.com/TheLynxHub/LynxMenu/releases/tag/v0.1.0",
        "draft": false,
        "assets": [
            {
                "name": "LynxMenu-Setup.exe",
                "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.1.0/LynxMenu-Setup.exe",
                "size": 99999
            },
            {
                "name": "LynxMenu-Setup.exe.sha256",
                "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.1.0/LynxMenu-Setup.exe.sha256"
            }
        ]
    }"###;
    let info = parse_release_json(json).unwrap();
    assert_eq!(
        info.setup_url.as_deref(),
        Some("https://github.com/TheLynxHub/LynxMenu/releases/download/v0.1.0/LynxMenu-Setup.exe")
    );
    assert_eq!(
        info.sha256_url.as_deref(),
        Some("https://github.com/TheLynxHub/LynxMenu/releases/download/v0.1.0/LynxMenu-Setup.exe.sha256")
    );
}

#[test]
fn categorizes_release_notes_into_four_buckets() {
    let md = "\
## Highlights
- Added dark mode
## Performance
- Faster menu startup
## Bug Fixes
- Fixed Explorer crash
## Chore
- Updated README
";
    let cat = categorize_release_notes(md);
    let order: Vec<ReleaseCategory> = cat.sections.iter().map(|(c, _)| *c).collect();
    assert_eq!(order, ReleaseCategory::ALL);
    assert_eq!(cat.sections[0].1.len(), 1);
    assert_eq!(cat.sections[1].1.len(), 1);
    assert_eq!(cat.sections[2].1.len(), 1);
    assert_eq!(cat.sections[3].1.len(), 1);
    assert!(cat.intro.is_empty());

    // Unheaded bullets still classify sensibly and empty buckets are omitted.
    let unheaded = categorize_release_notes("- Fix typo\n- Add export\n- Misc tweak\n");
    let order2: Vec<ReleaseCategory> = unheaded.sections.iter().map(|(c, _)| *c).collect();
    assert_eq!(
        order2,
        vec![
            ReleaseCategory::NewFeatures,
            ReleaseCategory::BugFixes,
            ReleaseCategory::MinorChanges,
        ]
    );
    // Exact GitHub release template headings with emojis and varying `#` levels.
    let emoji_md = "\
## ✨ New Features
- Added update checker
### ⚡ Improvements
- Faster startup
#### 🐛 Bug Fixes
- Fixed Explorer hang
# 📌 Minor Changes
- Updated translations
";
    let cat3 = categorize_release_notes(emoji_md);
    let order3: Vec<ReleaseCategory> = cat3.sections.iter().map(|(c, _)| *c).collect();
    assert_eq!(order3, ReleaseCategory::ALL);
}

#[test]
fn parses_intro_callouts_nested_lists_and_rich_inline_markdown() {
    let md = "\
This release switches from `LowDB` to **SQLite**.

> [!NOTE]
> LynxMenu is free.

> [!WARNING]
> Backup **settings** first!

### ✨ New Features
- **Localization**
  - Persian and Arabic RTL
  - Switch via **Settings > General**

### ⚡ Improvements
- See [GitHub](https://github.com/TheLynxHub/LynxMenu/releases), ~~old~~ and *new*!
";
    let cat = categorize_release_notes(md);
    assert_eq!(cat.intro.len(), 3);
    assert!(matches!(cat.intro[0], ReleaseEntry::Paragraph(_)));
    assert!(matches!(
        cat.intro[1],
        ReleaseEntry::Callout {
            kind: CalloutKind::Note,
            ..
        }
    ));
    assert!(matches!(
        cat.intro[2],
        ReleaseEntry::Callout {
            kind: CalloutKind::Warning,
            ..
        }
    ));

    let new_items = &cat.sections[0].1;
    assert_eq!(new_items.len(), 3);
    assert!(matches!(new_items[0], ReleaseEntry::Bullet { depth: 0, .. }));
    assert!(matches!(new_items[1], ReleaseEntry::Bullet { depth: 1, .. }));
    assert!(matches!(new_items[2], ReleaseEntry::Bullet { depth: 1, .. }));

    let rt = parse_rich_text("Use `SQLite` with **bold**, *italic*, ~~old~~, and [Docs](https://example.com).");
    assert_eq!(rt.text, "Use SQLite with bold, italic, old, and Docs.");
    assert!(rt.spans.iter().any(|s| s.kind == RichSpanKind::Code));
    assert!(rt.spans.iter().any(|s| s.kind == RichSpanKind::Bold));
    assert!(rt.spans.iter().any(|s| s.kind == RichSpanKind::Italic));
    assert!(rt.spans.iter().any(|s| s.kind == RichSpanKind::Strikethrough));
    assert!(rt.spans.iter().any(|s| matches!(&s.kind, RichSpanKind::Link(u) if u == "https://example.com")));
}

#[test]
fn separates_source_section_from_minor_changes() {
    let md = "\
### 📌 Minor Changes
- Added version numbers to download filenames.
- Added product details to Windows file properties.
- Capped the optional debug log at 5 MB.

### 🌱 Source
- Full Changes: [`v0.1.0 -> v0.2.0`](https://github.com/TheLynxHub/LynxMenu/compare/abc...def)
- Source Point: [`def1234`](https://github.com/TheLynxHub/LynxMenu/tree/def)
";
    let cat = categorize_release_notes(md);
    assert_eq!(cat.sections.len(), 1);
    assert_eq!(cat.sections[0].0, ReleaseCategory::MinorChanges);
    assert_eq!(cat.sections[0].1.len(), 3);
    assert_eq!(cat.source.len(), 2);
    assert!(matches!(&cat.source[0], ReleaseEntry::Bullet { depth: 0, content } if content.text.starts_with("Full Changes:")));
    assert!(matches!(&cat.source[1], ReleaseEntry::Bullet { depth: 0, content } if content.text.starts_with("Source Point:")));
}

#[test]
fn ready_installer_verification_and_auto_install_flag() {
    let mut info = ReleaseInfo {
        version: "0.2.0".to_string(),
        tag_name: "v0.2.0".to_string(),
        html_url: RELEASES_PAGE_URL.to_string(),
        published_date: None,
        body: String::new(),
        setup_url: None,
        setup_size: None,
        sha256: None,
        sha256_url: None,
    };
    assert!(!info.can_auto_install());
    info.setup_url = Some("https://example.com/setup.exe".to_string());
    assert!(!info.can_auto_install());
    info.sha256 = Some("0".repeat(64));
    assert!(info.can_auto_install());

    let tmp = std::env::temp_dir().join(format!("lynxmenu-ready-test-{}.bin", std::process::id()));
    std::fs::write(&tmp, b"abc").unwrap();
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(verify_ready_installer(&tmp, expected));
    assert!(!verify_ready_installer(&tmp, &"0".repeat(64)));
    std::fs::remove_file(&tmp).unwrap();
    assert!(!verify_ready_installer(&tmp, expected));
}
