//! The check and the token enrichment over `tests/fixtures/small`, a one-of-each design. The
//! Kotlin itself is written by `tools design generate` from `design/templates/`, and
//! `tools design check` fails when a committed file differs from it.

use std::error::Error;
use std::path::Path;

use gatuno_design_tokens::{check, tokens_for_generation};
use serde_json::{Value, json};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

fn fixture(name: &str) -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/small")
        .join(name);
    Ok(std::fs::read_to_string(path)?)
}

fn put(root: &Path, relative: &str, text: &str) -> TestResult {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)?;
    Ok(())
}

/// A repository with one feature module, its surface, the shell surface and a
/// font file, around the given design and document.
fn repository(design: &str, document: &str) -> Result<TempDir, Box<dyn Error>> {
    let root = TempDir::new()?;
    put(root.path(), ".impeccable/design.json", design)?;
    put(root.path(), "DESIGN.md", document)?;
    let surface = fixture("surface.md")?;
    put(root.path(), ".impeccable/surfaces/home.md", &surface)?;
    put(root.path(), ".impeccable/surfaces/shell.md", &surface)?;
    put(
        root.path(),
        "android-native/features/home/build.gradle.kts",
        "",
    )?;
    put(
        root.path(),
        "android-native/design-system/src/main/res/font/manrope_regular.ttf",
        "",
    )?;
    Ok(root)
}

fn clean() -> Result<TempDir, Box<dyn Error>> {
    repository(&fixture("design.json")?, &fixture("DESIGN.md")?)
}

fn violations(root: &Path) -> Result<String, Box<dyn Error>> {
    Ok(check(root)?.join("\n"))
}

#[test]
fn a_consistent_repository_passes() {
    assert_eq!(
        violations(clean().expect("setup").path()).expect("setup"),
        ""
    );
}

/// What `tools design migrate` writes of the fixture, as far as the enrichment reads it.
fn migrated() -> String {
    let token = || json!({ "$extensions": { "tools.design": { "platforms": {} } } });
    json!({
        "$description": "Design tokens",
        "color": { "$type": "color", "color/bg": token(), "color/menu": token() },
        "typography": { "Corpo/Padrão": token() },
        "radius": { "radius/sm": token() },
        "effects": { "Vidro/Leve": token() },
        "readerThemes": { "leitura/fundo": token() },
    })
    .to_string()
}

fn enriched(design: &str) -> Result<Value, Box<dyn Error>> {
    let root = repository(design, &fixture("DESIGN.md")?)?;
    Ok(serde_json::from_str(&tokens_for_generation(
        root.path(),
        &migrated(),
    )?)?)
}

/// The value at the JSON pointer `path`, `null` when there is none.
fn value_at(tokens: &Value, path: &str) -> Value {
    tokens.pointer(path).cloned().unwrap_or_default()
}

fn compose_of(tokens: &Value, group: &str, key: &str) -> Value {
    // `/` inside a key is `~1` in a JSON pointer.
    let key = key.replace('/', "~1");
    value_at(
        tokens,
        &format!("/{group}/{key}/$extensions/tools.design/platforms/compose"),
    )
}

#[test]
fn each_token_gets_its_compose_mapping() {
    let tokens = enriched(&fixture("design.json").expect("setup")).expect("enriched");
    assert_eq!(
        compose_of(&tokens, "color", "color/bg"),
        json!({ "status": "match", "target": "colorScheme.surface + colorScheme.background" })
    );
    assert_eq!(
        value_at(&compose_of(&tokens, "radius", "radius/sm"), "/target"),
        "GatunoRadius.sm"
    );
    assert_eq!(
        value_at(
            &compose_of(&tokens, "readerThemes", "leitura/fundo"),
            "/target"
        ),
        "ReaderPalette.background"
    );
    assert_eq!(
        compose_of(&tokens, "effects", "Vidro/Leve"),
        json!({ "status": "missing" })
    );
    assert_eq!(value_at(&tokens, "/color/$type"), "color");
}

#[test]
fn the_templates_get_the_roles_themes_fonts_and_gradient() {
    let tokens = enriched(&fixture("design.json").expect("setup")).expect("enriched");
    let shared = value_at(&tokens, "/$extensions/gatuno.compose");
    assert_eq!(
        value_at(&shared, "/roles"),
        json!([
            { "role": "background", "token": "color/bg" },
            { "role": "surface", "token": "color/bg" },
        ])
    );
    assert_eq!(
        value_at(&shared, "/readerModes"),
        json!([{ "name": "Padrão", "property": "Padrao" }])
    );
    assert_eq!(value_at(&shared, "/themes/1/property"), "Light");
    assert_eq!(
        value_at(&shared, "/fonts"),
        json!([{ "property": "Manrope", "files": [{ "resource": "manrope_regular", "weight": 400 }] }])
    );
    assert_eq!(value_at(&shared, "/gradient/1/position"), "0.55f");
}

#[test]
fn a_text_style_keeps_the_line_height_as_the_design_states_it() {
    let design = fixture("design.json").expect("setup");
    let percent = enriched(&design).expect("enriched");
    let style = |tokens: &Value| {
        value_at(
            tokens,
            "/typography/Corpo~1Padrão/$extensions/gatuno.compose",
        )
    };
    assert_eq!(
        value_at(&style(&percent), "/lineHeight"),
        "(16f * 160 / 100).sp"
    );
    assert_eq!(value_at(&style(&percent), "/family"), "Manrope");
    let fixed = enriched(&design.replace("\"lineHeightPercent\": 160", "\"lineHeightPx\": 24"))
        .expect("enriched");
    assert_eq!(value_at(&style(&fixed), "/lineHeight"), "24.sp");
}

#[test]
fn a_design_without_what_a_template_writes_is_rejected() {
    let design = fixture("design.json").expect("setup");
    let no_height = design.replace("\"lineHeightPercent\": 160,", "");
    assert!(
        enriched(&no_height)
            .expect_err("no line height")
            .to_string()
            .contains("has no line height")
    );
    let no_gradient = design.replace("GatunoColors.backgroundGradient", "GatunoColors.other");
    assert!(
        enriched(&no_gradient)
            .expect_err("no gradient")
            .to_string()
            .contains("no paint style targets")
    );
}

#[test]
fn a_flutter_field_or_a_dart_path_is_rejected() {
    let design = fixture("design.json").expect("setup")
        .replace("\"compose\": { \"target\": \"GatunoColors.menu\" }", "\"compose\": { \"target\": \"GatunoColors.menu\" }, \"flutter\": { \"target\": \"lib/core/theme/theme.dart\" }");
    let found = violations(
        repository(&design, &fixture("DESIGN.md").expect("setup"))
            .expect("setup")
            .path(),
    )
    .expect("setup");
    assert!(found.contains("flutter fields are gone"), "{found}");
    assert!(found.contains("lib/core/theme"), "{found}");
}

#[test]
fn a_bad_hex_is_rejected() {
    let design = fixture("design.json")
        .expect("setup")
        .replace("#ffffffe5", "#fffff");
    let root = TempDir::new().expect("setup");
    put(root.path(), ".impeccable/design.json", &design).expect("setup");
    put(
        root.path(),
        "DESIGN.md",
        &fixture("DESIGN.md").expect("setup"),
    )
    .expect("setup");
    assert!(
        violations(root.path())
            .expect("setup")
            .contains("bad hex for theme Light")
    );
}

#[test]
fn a_token_missing_from_design_md_is_reported() {
    let document = fixture("DESIGN.md")
        .expect("setup")
        .replace("`size/rail`", "size rail");
    let found = violations(
        repository(&fixture("design.json").expect("setup"), &document)
            .expect("setup")
            .path(),
    )
    .expect("setup");
    assert!(
        found.contains("does not mention token `size/rail`"),
        "{found}"
    );
}

#[test]
fn a_gap_id_missing_from_design_md_is_reported() {
    let document = fixture("DESIGN.md")
        .expect("setup")
        .replace("**figma-contrast**", "figma-contrast");
    let found = violations(
        repository(&fixture("design.json").expect("setup"), &document)
            .expect("setup")
            .path(),
    )
    .expect("setup");
    assert!(found.contains("lacks gap id figma-contrast"), "{found}");
}

#[test]
fn a_value_that_differs_in_a_design_md_table_is_reported() {
    let document = fixture("DESIGN.md")
        .expect("setup")
        .replace("`#eeeeee`", "`#efefef`");
    let found = violations(
        repository(&fixture("design.json").expect("setup"), &document)
            .expect("setup")
            .path(),
    )
    .expect("setup");
    assert!(
        found.contains("color/bg in Light is #efefef, design.json has #eeeeee"),
        "{found}"
    );
    let document = fixture("DESIGN.md")
        .expect("setup")
        .replace("| 400 | 16 |", "| 400 | 17 |");
    let found = violations(
        repository(&fixture("design.json").expect("setup"), &document)
            .expect("setup")
            .path(),
    )
    .expect("setup");
    assert!(found.contains("size is 17"), "{found}");
}

#[test]
fn a_surface_that_names_an_unknown_token_is_reported() {
    let root = clean().expect("setup");
    let surface = fixture("surface.md")
        .expect("setup")
        .replace("`color/bg`", "`color/nope`");
    put(root.path(), ".impeccable/surfaces/home.md", &surface).expect("setup");
    assert!(
        violations(root.path())
            .expect("setup")
            .contains("home.md: unknown token `color/nope`")
    );
}

fn surface_violations_after(change: impl FnOnce(&Path)) -> Result<String, Box<dyn Error>> {
    let root = clean()?;
    change(root.path());
    violations(root.path())
}

#[test]
fn a_feature_module_without_a_surface_file_is_reported() {
    let found = surface_violations_after(|root| {
        put(root, "android-native/features/library/build.gradle.kts", "").expect("setup");
    })
    .expect("check runs");
    assert!(
        found.contains("missing surface file: .impeccable/surfaces/library.md"),
        "{found}"
    );
}

#[test]
fn the_shell_surface_is_required() {
    let found = surface_violations_after(|root| {
        std::fs::remove_file(root.join(".impeccable/surfaces/shell.md")).expect("setup");
    })
    .expect("check runs");
    assert!(
        found.contains("missing surface file: .impeccable/surfaces/shell.md"),
        "{found}"
    );
}

#[test]
fn a_surface_file_without_a_module_is_reported() {
    let found = surface_violations_after(|root| {
        put(
            root,
            ".impeccable/surfaces/extra.md",
            &fixture("surface.md").expect("setup"),
        )
        .expect("setup");
    })
    .expect("check runs");
    assert!(
        found.contains("unexpected surface file: .impeccable/surfaces/extra.md"),
        "{found}"
    );
}

#[test]
fn a_font_file_that_is_not_a_resource_is_reported() {
    let root = clean().expect("setup");
    std::fs::remove_file(
        root.path()
            .join("android-native/design-system/src/main/res/font/manrope_regular.ttf"),
    )
    .expect("setup");
    assert!(
        violations(root.path())
            .expect("setup")
            .contains("res/font has no file named manrope_regular")
    );
}
