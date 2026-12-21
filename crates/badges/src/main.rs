use serde::Deserialize;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const GITHUB_REPO: &str = "TheLynxHub/LynxMenu";
const RADIUS: f64 = 8.0;
const LABEL_COLOR_DARK: &str = "#161923";
const LABEL_COLOR_LIGHT: &str = "#F3F5FA";
const OUTPUT_DIR: &str = "readme";

#[derive(Clone)]
struct MetricBadge {
    label: &'static str,
    value: String,
    icon: &'static str,
    url: Option<&'static str>,
}

struct CommunityButton {
    brand: &'static str,
    label: &'static str,
    url: &'static str,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    assets: Option<Vec<GitHubAsset>>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    download_count: Option<u64>,
}

struct LiveReleaseStats {
    version: String,
    date: String,
    downloads: String,
}

fn default_metrics() -> Vec<MetricBadge> {
    vec![
        MetricBadge {
            label: "Windows 11",
            value: "x64".into(),
            icon: "windows",
            url: Some("https://github.com/TheLynxHub/LynxMenu/releases"),
        },
        MetricBadge {
            label: "Releases",
            value: "V0.1.0".into(),
            icon: "tag",
            url: Some("https://github.com/TheLynxHub/LynxMenu/releases/latest"),
        },
        MetricBadge {
            label: "Updated",
            value: "soon".into(),
            icon: "calendar",
            url: Some("https://github.com/TheLynxHub/LynxMenu/releases"),
        },
        MetricBadge {
            label: "Downloads",
            value: "0".into(),
            icon: "download",
            url: Some("https://github.com/TheLynxHub/LynxMenu/releases"),
        },
        MetricBadge {
            label: "License",
            value: "AGPL-3.0".into(),
            icon: "shield",
            url: Some("https://github.com/TheLynxHub/LynxMenu/blob/main/LICENSE"),
        },
    ]
}

fn default_community() -> Vec<CommunityButton> {
    vec![CommunityButton {
        brand: "discord",
        label: "DISCORD",
        url: "https://discord.gg/e8rBzhtcnK",
    }]
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn create_rounded_rect_path(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    mut tl: f64,
    mut tr: f64,
    mut br: f64,
    mut bl: f64,
) -> String {
    let clamp = |sum: f64, limit: f64| if sum > limit { limit / sum } else { 1.0 };
    let scale = clamp(tl + tr, w)
        .min(clamp(bl + br, w))
        .min(clamp(tl + bl, h))
        .min(clamp(tr + br, h))
        .min(1.0);

    tl = round2(tl * scale);
    tr = round2(tr * scale);
    br = round2(br * scale);
    bl = round2(bl * scale);

    let seg_tr = if tr > 0.0 {
        format!("A {tr} {tr} 0 0 1 {} {}", x + w, y + tr)
    } else {
        format!("L {} {y}", x + w)
    };
    let seg_br = if br > 0.0 {
        format!("A {br} {br} 0 0 1 {} {}", x + w - br, y + h)
    } else {
        format!("L {} {}", x + w, y + h)
    };
    let seg_bl = if bl > 0.0 {
        format!("A {bl} {bl} 0 0 1 {x} {}", y + h - bl)
    } else {
        format!("L {x} {}", y + h)
    };
    let seg_tl = if tl > 0.0 {
        format!("A {tl} {tl} 0 0 1 {} {y}", x + tl)
    } else {
        format!("L {x} {y}")
    };

    format!(
        "M {} {y} H {} {seg_tr} V {} {seg_br} H {} {seg_bl} V {} {seg_tl} Z",
        x + tl,
        x + w - tr,
        y + h - br,
        x + bl,
        y + tl
    )
}

fn badge_icon_svg(icon: &str, color: &str) -> String {
    match icon {
        "windows" => format!(
            r#"<path fill="{color}" d="M2 4.5 10.5 3.3v8H2v-6.8zm9.5-1.4L22 1.7v9.6H11.5V3.1zM2 12.7h8.5v8L2 19.5v-6.8zm9.5 0H22v9.6l-10.5-1.4v-8.2z"/>"#
        ),
        "calendar" => format!(
            r#"<g fill="{color}">
          <path d="M6.96 2c.418 0 .756.31.756.692V4.09c.67-.012 1.422-.012 2.268-.012h4.032c.846 0 1.597 0 2.268.012V2.692c0-.382.338-.692.756-.692s.756.31.756.692V4.15c1.45.106 2.403.368 3.103 1.008c.7.641.985 1.513 1.101 2.842v1H2V8c.116-1.329.401-2.2 1.101-2.842c.7-.64 1.652-.902 3.103-1.008V2.692c0-.382.339-.692.756-.692"/>
          <path d="M22 14v-2c0-.839-.013-2.335-.026-3H2.006c-.013.665 0 2.161 0 3v2c0 3.771 0 5.657 1.17 6.828C4.349 22 6.234 22 10.004 22h4c3.77 0 5.654 0 6.826-1.172C22 19.657 22 17.771 22 14" opacity="0.5"/>
          <path d="M18 16.5a1.5 1.5 0 1 1-3 0a1.5 1.5 0 0 1 3 0"/>
        </g>"#
        ),
        "download" => format!(
            r#"<g fill="{color}">
          <path d="M22 16v-1c0-2.828 0-4.242-.879-5.12C20.242 9 18.828 9 16 9H8c-2.829 0-4.243 0-5.122.88C2 10.757 2 12.17 2 14.997V16c0 2.829 0 4.243.879 5.122C3.757 22 5.172 22 8 22h8c2.828 0 4.243 0 5.121-.878C22 20.242 22 18.829 22 16" opacity="0.5"/>
          <path fill-rule="evenodd" d="M12 1.25a.75.75 0 0 0-.75.75v10.973l-1.68-1.961a.75.75 0 1 0-1.14.976l3 3.5a.75.75 0 0 0 1.14 0l3-3.5a.75.75 0 1 0-1.14-.976l-1.68 1.96V2a.75.75 0 0 0-.75-.75" clip-rule="evenodd"/>
        </g>"#
        ),
        "shield" => format!(
            r#"<g fill="{color}">
          <path opacity="0.5" d="M3 10.417c0-3.198 0-4.797.378-5.335c.377-.537 1.88-1.052 4.887-2.081l.573-.196C10.405 2.268 11.188 2 12 2s1.595.268 3.162.805l.573.196c3.007 1.029 4.51 1.544 4.887 2.081C21 5.62 21 7.22 21 10.417v1.574c0 5.638-4.239 8.375-6.899 9.536C13.38 21.842 13.02 22 12 22s-1.38-.158-2.101-.473C7.239 20.365 3 17.63 3 11.991z"/>
          <path fill-rule="evenodd" d="M15.53 9.47a.75.75 0 0 1 0 1.06l-4 4a.75.75 0 0 1-1.06 0l-2-2a.75.75 0 1 1 1.06-1.06L11 12.94l3.47-3.47a.75.75 0 0 1 1.06 0" clip-rule="evenodd"/>
        </g>"#
        ),
        "discord" => format!(
            r#"<path fill="{color}" d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994.021-.041.001-.09-.041-.106a13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.061 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.893.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z"/>"#
        ),
        _ => format!(
            r#"<g fill="{color}">
          <path fill-rule="evenodd" d="M14 22h-4c-3.771 0-5.657 0-6.828-1.172C2 19.657 2 17.771 2 14v-4c0-3.771 0-5.657 1.172-6.828C4.343 2 6.239 2 10.03 2c.606 0 1.091 0 1.5.017c-.013.08-.02.161-.02.244l-.01 2.834c0 1.097 0 2.067.105 2.848c.114.847.375 1.694 1.067 2.386c.69.69 1.538.952 2.385 1.066c.781.105 1.751.105 2.848.105h4.052c.043.534.043 1.19.043 2.063V14c0 3.771 0 5.657-1.172 6.828C19.657 22 17.771 22 14 22" clip-rule="evenodd" opacity="0.5"/>
          <path d="M10.56 15.498a.75.75 0 1 0-1.12-.996l-2.107 2.37l-.772-.87a.75.75 0 0 0-1.122.996l1.334 1.5a.75.75 0 0 0 1.12 0zm.95-13.238l-.01 2.835c0 1.097 0 2.066.105 2.848c.114.847.375 1.694 1.067 2.385c.69.691 1.538.953 2.385 1.067c.781.105 1.751.105 2.848.105h4.052c.013.155.022.321.028.5H22c0-.268 0-.402-.01-.56a5.322 5.322 0 0 0-.958-2.641c-.094-.128-.158-.204-.285-.357C19.954 7.494 18.91 6.312 18 5.5c-.81-.724-1.921-1.515-2.89-2.161c-.832-.556-1.248-.834-1.819-1.04a5.488 5.488 0 0 0-.506-.154c-.384-.095-.758-.128-1.285-.14z"/>
        </g>"#
        ),
    }
}

fn shared_defs() -> String {
    format!(
        r##"  <defs>
    <style>
      @import url('https://fonts.googleapis.com/css2?family=Nunito:wght@400;500;600;700;800;900&amp;display=swap');

      :root {{
        --badge-label-bg: {LABEL_COLOR_DARK};
        --badge-label-text: #f0f6fc;
        --badge-label-icon: #c9d1d9;
        --badge-border: rgba(255, 255, 255, 0.10);
      }}

      @media (prefers-color-scheme: light) {{
        :root {{
          --badge-label-bg: {LABEL_COLOR_LIGHT};
          --badge-label-text: #1F2328;
          --badge-label-icon: #424a53;
          --badge-border: rgba(15, 23, 42, 0.10);
        }}
      }}

      .interactive-badge {{
        cursor: pointer;
        text-decoration: none;
      }}
      .font-badge {{
        font-family: 'Nunito', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif;
        text-rendering: geometricPrecision;
        -webkit-font-smoothing: antialiased;
      }}
      .badge-left-bg {{ fill: var(--badge-label-bg); }}
      .badge-left-text {{ fill: var(--badge-label-text); }}
      .badge-left-icon {{ color: var(--badge-label-icon); fill: var(--badge-label-icon); }}
    </style>
    <linearGradient id="lynx-accent" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#7C3AED" />
      <stop offset="100%" stop-color="#2563EB" />
    </linearGradient>
    <linearGradient id="discord-grad" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#6875F5" />
      <stop offset="100%" stop-color="#4F5CE6" />
    </linearGradient>
  </defs>"##
    )
}

fn render_metric_snippet(item: &MetricBadge, x: f64, y: f64) -> (String, f64, f64) {
    let left_w = (6.0 + 16.0 + (item.label.len() as f64 * 6.6).round() + 6.0).max(50.0);
    let right_w = ((item.value.len() as f64 * 7.0).round() + 12.0).max(28.0);
    let total_w = left_w + right_w;
    let h = 20.0;

    let label = escape_xml(item.label);
    let value = escape_xml(&item.value);
    let left_path = create_rounded_rect_path(0.0, 0.0, left_w, h, RADIUS, 0.0, 0.0, RADIUS);
    let right_path = create_rounded_rect_path(left_w, 0.0, right_w, h, 0.0, RADIUS, RADIUS, 0.0);
    let border_r = (RADIUS - 0.5).max(0.0);
    let icon = badge_icon_svg(item.icon, "currentColor");

    let group = format!(
        r##"    <g transform="translate({x}, {y})" class="metric-badge" text-rendering="geometricPrecision" shape-rendering="geometricPrecision">
      <title>{label}: {value}</title>
      <path d="{left_path}" class="badge-left-bg" />
      <g transform="translate(5, 4)">
        <svg width="12" height="12" viewBox="0 0 24 24" class="badge-left-icon">
          {icon}
        </svg>
      </g>
      <text x="21" y="{}" dominant-baseline="central" class="font-badge badge-left-text" font-size="10.5px" font-weight="700" letter-spacing="0.15px">{label}</text>
      <path d="{right_path}" fill="url(#lynx-accent)" />
      <text x="{}" y="{}" text-anchor="middle" dominant-baseline="central" class="font-badge" font-size="11px" font-weight="600" fill="#ffffff" letter-spacing="0.15px">{value}</text>
      <rect x="0.5" y="0.5" width="{}" height="{}" rx="{border_r}" ry="{border_r}" fill="none" stroke="var(--badge-border)" stroke-width="1" />
    </g>"##,
        h / 2.0,
        left_w + right_w / 2.0,
        h / 2.0,
        total_w - 1.0,
        h - 1.0
    );

    let svg = match item.url {
        Some(url) => format!(
            r#"<a href="{}" target="_blank" rel="noopener noreferrer" class="interactive-badge">{group}</a>"#,
            escape_xml(url)
        ),
        None => group,
    };

    (svg, total_w, h)
}

fn build_metric_svg(item: &MetricBadge) -> String {
    let (snippet, w, h) = render_metric_snippet(item, 0.0, 0.0);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" text-rendering="geometricPrecision" shape-rendering="geometricPrecision">
{}
{snippet}
</svg>"##,
        shared_defs()
    )
}

fn build_community_button_svg(item: &CommunityButton) -> String {
    let h = 28.0;
    let w = (20.0 + (item.label.len() as f64 * 7.8).round() + 24.0).max(106.0);
    let label = escape_xml(item.label);
    let url = escape_xml(item.url);
    let r = (RADIUS - 0.5).max(0.0);
    let icon = badge_icon_svg(item.brand, "#ffffff");

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" text-rendering="geometricPrecision" shape-rendering="geometricPrecision">
{}
  <a href="{url}" target="_blank" rel="noopener noreferrer" class="interactive-badge">
    <g class="brand-cta-button" text-rendering="geometricPrecision" shape-rendering="geometricPrecision">
      <title>{label}</title>
      <rect x="0.5" y="0.5" width="{}" height="{}" rx="{r}" ry="{r}" fill="url(#discord-grad)" stroke="rgba(255, 255, 255, 0.16)" stroke-width="1" />
      <g transform="translate(10, 6)">
        <svg width="16" height="16" viewBox="0 0 24 24">
          {icon}
        </svg>
      </g>
      <text x="33" y="{}" dominant-baseline="central" class="font-badge" font-size="12px" font-weight="900" fill="#ffffff" letter-spacing="0.5px">{label}</text>
    </g>
  </a>
</svg>"##,
        shared_defs(),
        w - 1.0,
        h - 1.0,
        h / 2.0
    )
}

fn format_downloads(total: u64) -> String {
    if total >= 1_000_000 {
        let s = format!("{:.1}", total as f64 / 1_000_000.0);
        format!("{}M", s.trim_end_matches(".0"))
    } else if total >= 10_000 {
        format!("{}k", (total as f64 / 1000.0).round() as u64)
    } else if total >= 1_000 {
        let s = format!("{:.1}", total as f64 / 1_000.0);
        format!("{}k", s.trim_end_matches(".0"))
    } else {
        total.to_string()
    }
}

/// Howard Hinnant's days-from-civil algorithm (avoids pulling in chrono).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn format_relative_date(iso: &str, now_days: i64) -> String {
    let date_part = iso.split('T').next().unwrap_or("");
    let mut parts = date_part.split('-');
    let (Some(y), Some(m), Some(d)) = (
        parts.next().and_then(|s| s.parse::<i64>().ok()),
        parts.next().and_then(|s| s.parse::<u32>().ok()),
        parts.next().and_then(|s| s.parse::<u32>().ok()),
    ) else {
        return "recent".into();
    };

    let diff = now_days - days_from_civil(y, m, d);
    if diff <= 0 {
        "today".into()
    } else if diff == 1 {
        "yesterday".into()
    } else if diff < 7 {
        format!("{diff} days ago")
    } else if diff < 30 {
        format!("{} weeks ago", diff / 7)
    } else {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let month = MONTHS.get((m.saturating_sub(1)) as usize).copied().unwrap_or("?");
        format!("{month} {d}")
    }
}

fn release_stats_from_list(
    releases: &[GitHubRelease],
    now_days: i64,
) -> Option<LiveReleaseStats> {
    // Authenticated /releases includes drafts; skip drafts and prereleases for the latest badge.
    let latest = releases.iter().find(|r| !r.draft && !r.prerelease)?;

    let version = match latest.tag_name.as_deref().filter(|s| !s.is_empty()) {
        Some(tag) if tag.starts_with('v') || tag.starts_with('V') => format!("V{}", &tag[1..]),
        Some(tag) => format!("V{tag}"),
        None => "V0.1.0".into(),
    };

    let date = latest
        .published_at
        .as_deref()
        .map(|iso| format_relative_date(iso, now_days))
        .unwrap_or_else(|| "recent".into());

    let total: u64 = releases
        .iter()
        .filter(|r| !r.draft)
        .flat_map(|r| r.assets.as_deref().unwrap_or(&[]))
        .filter_map(|a| a.download_count)
        .sum();

    Some(LiveReleaseStats {
        version,
        date,
        downloads: format_downloads(total),
    })
}

fn fetch_latest_release(repo: &str) -> Option<LiveReleaseStats> {
    // shortcut: uses system curl to avoid async HTTP crate bloat; preinstalled on Windows 11 and Ubuntu CI.
    let mut cmd = Command::new("curl");
    cmd.args([
        "-fsSL",
        "--max-time",
        "5",
        "-H",
        "User-Agent: LynxMenu-Badges",
        "-H",
        "Accept: application/vnd.github.v3+json",
    ]);
    if let Some(token) = std::env::var("GITHUB_TOKEN")
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty() && !t.contains(['\r', '\n']))
    {
        cmd.args(["-H", &format!("Authorization: Bearer {token}")]);
    }
    let output = cmd
        .arg(format!("https://api.github.com/repos/{repo}/releases"))
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let releases: Vec<GitHubRelease> = serde_json::from_slice(&output.stdout).ok()?;
    let now_days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs() as i64
        / 86_400;

    release_stats_from_list(&releases, now_days)
}

fn slug(label: &str) -> String {
    label
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

fn main() -> std::io::Result<()> {
    let offline = std::env::args().any(|a| a == "--no-fetch" || a == "--offline");
    let mut metrics = default_metrics();

    if !offline {
        if let Some(live) = fetch_latest_release(GITHUB_REPO) {
            println!(
                "[badges] Live GitHub releases: {} · {} · {}",
                live.version, live.date, live.downloads
            );
            for item in &mut metrics {
                match item.label {
                    "Releases" => item.value = live.version.clone(),
                    "Updated" => item.value = live.date.clone(),
                    "Downloads" => item.value = live.downloads.clone(),
                    _ => {}
                }
            }
        } else {
            println!("[badges] No live releases found for {GITHUB_REPO}, using configured fallback");
        }
    }

    fs::create_dir_all(OUTPUT_DIR)?;
    for m in &metrics {
        let path = Path::new(OUTPUT_DIR).join(format!("badge-{}.svg", slug(m.label)));
        fs::write(&path, build_metric_svg(m).trim())?;
        println!("√ Wrote {}", path.display());
    }
    for c in default_community() {
        let path = Path::new(OUTPUT_DIR).join(format!("button-{}.svg", c.brand));
        fs::write(&path, build_community_button_svg(&c).trim())?;
        println!("√ Wrote {}", path.display());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_download_counts() {
        assert_eq!(format_downloads(0), "0");
        assert_eq!(format_downloads(999), "999");
        assert_eq!(format_downloads(1_200), "1.2k");
        assert_eq!(format_downloads(49_321), "49k");
        assert_eq!(format_downloads(2_000_000), "2M");
    }

    #[test]
    fn formats_relative_dates() {
        let today = days_from_civil(2026, 12, 20);
        assert_eq!(format_relative_date("2026-12-20T10:00:00Z", today), "today");
        assert_eq!(format_relative_date("2026-12-19T10:00:00Z", today), "yesterday");
        assert_eq!(format_relative_date("2026-12-16T10:00:00Z", today), "4 days ago");
        assert_eq!(format_relative_date("2026-12-06T10:00:00Z", today), "2 weeks ago");
        assert_eq!(format_relative_date("2026-10-05T10:00:00Z", today), "Oct 5");
    }

    #[test]
    fn escapes_xml_and_slugs_labels() {
        assert_eq!(escape_xml("a<b>&\"c'"), "a&lt;b&gt;&amp;&quot;c&apos;");
        assert_eq!(slug("Windows 11"), "windows-11");
    }

    #[test]
    fn skips_drafts_and_prereleases_for_latest_version() {
        let today = days_from_civil(2026, 12, 20);
        let releases = vec![
            GitHubRelease {
                tag_name: Some("next".into()),
                published_at: None,
                draft: true,
                prerelease: false,
                assets: Some(vec![GitHubAsset {
                    download_count: Some(99),
                }]),
            },
            GitHubRelease {
                tag_name: Some("v0.2.0-beta.1".into()),
                published_at: Some("2026-12-20T08:00:00Z".into()),
                draft: false,
                prerelease: true,
                assets: Some(vec![GitHubAsset {
                    download_count: Some(10),
                }]),
            },
            GitHubRelease {
                tag_name: Some("v0.1.0".into()),
                published_at: Some("2026-12-19T10:00:00Z".into()),
                draft: false,
                prerelease: false,
                assets: Some(vec![
                    GitHubAsset {
                        download_count: Some(40),
                    },
                    GitHubAsset {
                        download_count: Some(5),
                    },
                ]),
            },
        ];

        let stats = release_stats_from_list(&releases, today).expect("stable release exists");
        assert_eq!(stats.version, "V0.1.0");
        assert_eq!(stats.date, "yesterday");
        assert_eq!(stats.downloads, "55");

        assert!(release_stats_from_list(&releases[..2], today).is_none());
    }
}
