"""Build the side-by-side performance edition of the recovered Android port."""
from hashlib import sha256

from angle_manifest import patch as prefer_system_angle


MENU = "assets/zs_vanilla/ui/mm_sidebar_settings.ui"
PACKAGE = "com.zerosievert.mobilerender"
OLD_PACKAGE = "com.zerosievert.experimental"
PROFILES = (
    # Label, scene scale, grass density, moving grass, fog/rain particles, low spec.
    # CPU-bound: preserve render scale/specular quality, remove dynamic scene work.
    ("CPU limitado · gráficos nítidos", 1.00, 0.05, False, False, False),
    # GPU-bound: reduce scene scale and specular work, keep dynamic scene effects off.
    ("GPU limitado · carga gráfica baja", 0.55, 0.05, False, False, True),
    ("Ahorro extremo (45%)", 0.45, 0.05, False, False, True),
    ("Bajo (60%)", 0.60, 0.15, False, False, True),
    ("Equilibrado (80%)", 0.80, 0.35, False, True, True),
    ("Alto (90%)", 0.90, 0.50, True, True, False),
    ("Original (100%)", 1.00, 0.60, True, True, False),
)


def performance_menu(source):
    # The recovered game supplies the DSL, the settings definitions and their persistence.
    # Reject an unknown menu instead of matching another page's settings_content array.
    if sha256(source).hexdigest() != "eadcbf45bd1b8262b49aa7305f2f4e0a47f08b7686ddae685508bc3134036378":
        raise ValueError("Unsupported settings menu")
    text = source.decode("utf-8").replace("\r\n", "\n")
    start = text.index('data.settings_title = "Settings - Performance"')
    end = text.index('label = "Languages"', start)
    page = text[start:end]
    header = "data.settings_content = [\n"
    view = 'UiReplace("main frame", "ZS_vanilla/ui/mm_settings.ui")'
    if page.count(header) != 1 or page.count(view) != 1:
        raise ValueError("Unexpected performance menu layout")

    buttons = []
    for label, scale, grass, sway, weather, low_spec in PROFILES:
        values = (
            ("resolution scaling", f"{scale:.2f}"),
            ("amount grass", f"{grass:.2f}"),
            ("dynamic grass", str(sway).lower()),
            ("fog rain", str(weather).lower()),
            ("low spec", str(low_spec).lower()),
        )
        calls = [f'\t\t\t\t\t\t\tSettingsSet("{key}", {value})' for key, value in values]
        buttons.extend([
            "\t\t\t\t\t{",
            f'\t\t\t\t\t\tname: "{label}",',
            '\t\t\t\t\t\tsetting: "low spec",',
            "\t\t\t\t\t\tforce_button: true,",
            "\t\t\t\t\t\tcallback: fn {",
            "\t\t\t\t\t\t\tCallInherited()",
            *calls,
            f'\t\t\t\t\t\t\tPopUpMessage("{label}")',
            "\t\t\t\t\t\t}",
            "\t\t\t\t\t},",
        ])
    page = page.replace(header, header + "\n".join(buttons) + "\n")
    page = page.replace(view, view.replace("mm_settings.ui", "mm_settings_scrollable.ui"))
    return (text[:start] + page + text[end:]).replace("\n", "\r\n").encode("utf-8")


def replace_utf16(data, old, new, count):
    before, after = old.encode("utf-16le"), new.encode("utf-16le")
    # Preserve offsets and lengths in the compiled XML/resources string pools.
    if len(before) != len(after) or data.count(before) != count:
        raise ValueError(f"Unexpected compiled Android resource for {old!r}")
    return data.replace(before, after)


def edition_files(apk):
    manifest = replace_utf16(apk.read("AndroidManifest.xml"), OLD_PACKAGE, PACKAGE, 4)
    manifest = prefer_system_angle(manifest, app_label="ZERO Sievert · Rendimiento",
                                   version_name="0.4.0-prof1", version_code=4)
    resources = replace_utf16(apk.read("resources.arsc"), OLD_PACKAGE, PACKAGE, 1)
    options = apk.read("assets/options.ini")
    old_product = b'PackageProduct="experimental"'
    if options.count(old_product) != 1:
        raise ValueError("Unknown GameMaker package configuration")
    return {
        "AndroidManifest.xml": manifest,
        "resources.arsc": resources,
        "assets/options.ini": options.replace(old_product, b'PackageProduct="mobilerender"'),
        MENU: performance_menu(apk.read(MENU)),
    }
