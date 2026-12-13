//! The generator and the check over `tests/fixtures/small`, a one-of-each design.

use std::error::Error;
use std::path::{Path, PathBuf};

use gatuno_design_tokens::generate::OUTPUT_DIR;
use gatuno_design_tokens::{check, write};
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
/// font file, around the given design and document; the Kotlin is generated.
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
    write(root.path())?;
    Ok(root)
}

fn clean() -> Result<TempDir, Box<dyn Error>> {
    repository(&fixture("design.json")?, &fixture("DESIGN.md")?)
}

fn generated(root: &Path, name: &str) -> PathBuf {
    root.join(OUTPUT_DIR).join(name)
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

fn text(name: &str) -> Result<String, Box<dyn Error>> {
    let root = clean()?;
    Ok(std::fs::read_to_string(generated(root.path(), name))?)
}

#[test]
fn each_theme_gets_a_colour_scheme() {
    let schemes = text("GeneratedColorSchemes.kt").expect("generated file");
    assert!(schemes.contains("internal val DarkColorScheme: ColorScheme = darkColorScheme("));
    assert!(schemes.contains("internal val LightColorScheme: ColorScheme = lightColorScheme("));
    assert!(schemes.contains("    surface = Color(0xFF000212),"));
}

#[test]
fn the_extra_colours_and_the_gradient_are_generated() {
    let extras = text("GeneratedGatunoColors.kt").expect("generated file");
    assert!(extras.contains("    menu = Color(0xCC000212),"));
    assert!(extras.contains("GradientStop(0.55f, Color(0xFF000212))"));
}

#[test]
fn the_reader_palettes_dimensions_and_fonts_are_generated() {
    assert!(
        text("GeneratedReaderPalettes.kt")
            .expect("generated file")
            .contains("val Padrao = ReaderPalette(")
    );
    assert!(
        text("GeneratedDimensions.kt")
            .expect("generated file")
            .contains("object GatunoRadius {\n    val sm = 4.dp")
    );
    assert!(
        text("GeneratedFonts.kt")
            .expect("generated file")
            .contains("Font(R.font.manrope_regular, FontWeight(400))")
    );
}

#[test]
fn running_the_generator_twice_gives_the_same_bytes() {
    let root = clean().expect("setup");
    let before = std::fs::read(generated(root.path(), "GeneratedColorSchemes.kt")).expect("setup");
    write(root.path()).expect("setup");
    assert_eq!(
        std::fs::read(generated(root.path(), "GeneratedColorSchemes.kt")).expect("setup"),
        before
    );
}

#[test]
fn a_hand_edited_generated_file_is_stale() {
    let root = clean().expect("setup");
    let path = generated(root.path(), "GeneratedDimensions.kt");
    std::fs::write(
        &path,
        format!(
            "{}// edit\n",
            std::fs::read_to_string(&path).expect("setup")
        ),
    )
    .expect("setup");
    assert!(
        violations(root.path())
            .expect("setup")
            .contains("GeneratedDimensions.kt is stale")
    );
}

#[test]
fn a_token_changed_in_the_json_makes_the_committed_kotlin_stale() {
    let root = clean().expect("setup");
    let design = fixture("design.json")
        .expect("setup")
        .replace("#eeeeee", "#efefef");
    put(root.path(), ".impeccable/design.json", &design).expect("setup");
    assert!(
        violations(root.path())
            .expect("setup")
            .contains("GeneratedColorSchemes.kt is stale")
    );
}

#[test]
fn a_missing_generated_file_is_stale() {
    let root = clean().expect("setup");
    std::fs::remove_file(generated(root.path(), "GeneratedFonts.kt")).expect("setup");
    assert!(
        violations(root.path())
            .expect("setup")
            .contains("GeneratedFonts.kt is stale or missing")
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
