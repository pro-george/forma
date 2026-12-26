#!/usr/bin/env python3
"""Write Forma's Pro Creative themes (light and night) from the role palettes below.

The key set is the Artea theme's, so nothing falls back to the kit's built-in blue.
Usage: scripts/forma-theme.py crates/look/themes
"""
import json
import sys
from pathlib import Path

out = Path(sys.argv[1])
artea = json.loads((out / "artea.json").read_text())
artea_night = json.loads((out / "artea-night.json").read_text())

# library.procreative.ro tokens: --pc-* (light) and the kit's global colours (dark).
L = dict(ink="#0b0b0b", ink2="#2b2b2b", dim="#6e6e6e", bg="#fafafa", alt="#ededed", surf="#ffffff", line="#dcdcdc",
         acc="#ff3c00", acc_ink="#a32700", acc_soft="#ffe3d9", acc_mid="#ff8a5c")
D = dict(ink="#f2f1ef", ink2="#b9b7b2", dim="#a8a6a1", bg="#0e0e10", alt="#17171a", surf="#1c1c20", line="#2e2e34",
         acc="#ff3c00", acc_ink="#ff7a4d", acc_soft="#3a1d12", acc_mid="#c8421a")


def light():
    p = L
    c = dict(artea["colors"])
    c.update({
        "accent": p["acc"], "accent_soft": p["alt"], "on_accent": "#ffffff",
        "app_bar": p["ink"], "app_bar_text": "#ffffff", "app_bar_separator": "#3a3a3a", "app_bar_tab_active": "#262626",
        "app_bar_hover": "#ffffff1c", "app_bar_hover_button": "#ffffff24", "app_bar_hover_strong": "#ffffff33",
        "app_bar_hover_subtle": "#ffffff12", "app_bar_icon": ["#ffffff", "#8c8c8c", p["acc"]],
        "logo": ["#ffffff", "#ffffff", p["acc"]],
        "toolbar": p["surf"], "panel": p["surf"], "panel_header": p["bg"], "heading_bg": "#f4f4f4", "subheading_bg": p["bg"],
        "border": p["line"], "text": p["ink"], "text_dim": p["dim"], "icon": p["ink2"], "icon_fill": p["line"],
        "hover": "#f1f1f1", "selected_bg": "#e6e6e6", "selected_ink": p["ink"],
        "dialog_bg": p["surf"], "dialog_body": p["surf"], "dialog_footer": p["bg"], "dialog_rule": p["alt"],
        "dialog_border": p["line"], "dialog_label": p["ink2"],
        "control_fill": p["surf"], "control_border": "#d2d2d2", "field": p["surf"],
        "form_ink": p["ink"], "form_dim": p["dim"], "form_primary": p["ink"], "form_primary_fill": p["ink"],
        "form_accent": p["ink"], "form_fill": p["ink"], "form_tab_ink": p["ink"], "form_soft": p["alt"],
        "tab_on_fill_dark": p["ink"],
        "overlay": "#ffffffeb", "timeline": p["bg"], "timeline_item": p["surf"], "timeline_marker": p["acc"],
        "glyph_bg": p["surf"], "glyph_edge": p["line"], "glyph_text": p["dim"],
        "navigator_face": p["surf"], "navigator_border": "#bdbdbd", "navigator_text": p["ink"], "navigator_hover": p["acc_soft"],
        "viewport_top": p["bg"], "viewport_bottom": "#e9e9e9", "grid": "#ececec", "grid_major": "#dddddd",
        "body": "#c9c9c9", "body_edge": p["ink"], "body_selected": "#ffa585",
        "sel_face": "#ff7547", "sel_edge": p["acc"], "sel_edge_rim": "#ffc2ad", "sel_vertex": p["acc"],
        "sel_profile": p["acc"] + "a0", "sel_profile_edge": p["acc"],
        "hover_edge": p["ink"], "hover_edge_halo": "#ffffff", "hover_profile": p["ink"] + "22", "hover_profile_edge": p["ink2"],
        "manipulator": p["acc"], "rubber_band": p["acc"], "box_window": p["acc"], "chip": p["acc"],
        "origin_plane": "#6e6e6e30", "origin_plane_edge": "#6e6e6ec8", "origin_plane_hover": p["acc"] + "60",
        "origin_point": p["ink2"], "construction_geom": "#6b6f76", "construction_plane": "#6b6f7638",
        "section_cap": "#9a9a9a", "sketch_fixed": p["ink"], "sketch_point": p["ink"], "sketch_centerline": p["ink2"],
        "file_rail": p["ink"], "file_rail_ink": "#ffffff", "file_rail_hover": "#262626",
    })
    c.update({"icons.floor": "#8c8c8c", "icons.fold": "#a8a8a8", "icons.highlight": "#ffffff", "icons.sheet_light": "#f1f1f1",
              "icons.stripe": p["ink"], "icons.marker_halo": "#0b0b0b96"})
    icon = dict(artea["icon_palette"])
    icon.update({"ink": p["ink"], "line": p["ink2"], "passive-1": "#ededed", "passive-2": "#c4c4c4", "passive-3": "#8c8c8c",
                 "guide": "#7a7a7a", "solid": ["#ffe0d4", p["acc_mid"], p["acc"]]})
    borders = {role: {"width": 1, "color": colour} for role, colour in
               [("primary", "#cfcfcf"), ("secondary", p["line"]), ("tertiary", "#e8e8e8"), ("container", p["line"]), ("control", "#d2d2d2")]}
    return {
        "order": 1,
        "provenance": "Forma's own theme, in the Pro Creative design language (library.procreative.ro): neutral white and near-black with one orange accent",
        "base": "light", "colors": c, "format": artea["format"], "name": "Pro Creative",
        "radii": RADII, "borders": borders, "icon_palette": icon,
    }


def night():
    p = D
    c = dict(artea_night["colors"])
    c.update({
        "accent": p["acc"], "accent_soft": "#2a2a30", "on_accent": p["bg"],
        "app_bar": "#060607", "app_bar_text": p["ink"], "app_bar_separator": p["line"], "app_bar_tab_active": p["surf"],
        "app_bar_hover": "#ffffff1a", "app_bar_hover_button": "#ffffff22", "app_bar_hover_strong": "#ffffff30",
        "app_bar_hover_subtle": "#ffffff10", "app_bar_icon": [p["ink"], "#7d7b77", p["acc"]],
        "logo": [p["ink"], p["ink"], p["acc"]],
        "toolbar": p["alt"], "panel": p["alt"], "panel_header": p["surf"], "heading_bg": p["surf"], "subheading_bg": "#1a1a1d",
        "border": p["line"], "text": p["ink"], "text_dim": p["dim"], "icon": "#dddbd7", "icon_fill": "#3a3a41",
        "hover": "#24242a", "selected_bg": "#303037", "selected_ink": "#ffffff",
        "dialog_bg": p["alt"], "dialog_body": p["alt"], "dialog_footer": "#131316", "dialog_rule": p["line"],
        "dialog_border": p["line"], "dialog_label": p["ink"],
        "control_fill": p["surf"], "control_border": "#3a3a41", "field": "#121214",
        "form_ink": p["ink"], "form_dim": p["dim"], "form_primary": p["ink"], "form_primary_fill": p["ink"],
        "form_accent": p["ink"], "form_fill": p["ink"], "form_tab_ink": p["ink"], "form_soft": "#2a2a30",
        "tab_on_fill_dark": p["bg"],
        "overlay": "#17171aeb", "timeline": p["alt"], "timeline_item": p["surf"], "timeline_marker": p["acc"],
        "glyph_bg": p["surf"], "glyph_edge": "#3a3a41", "glyph_text": p["ink2"],
        "navigator_face": p["surf"], "navigator_border": "#5a5a62", "navigator_text": p["ink"], "navigator_hover": p["acc_soft"],
        "viewport_top": "#141417", "viewport_bottom": "#0a0a0b", "grid": "#1c1c20", "grid_major": "#28282d",
        "body": "#8a8a90", "body_edge": p["ink"], "body_selected": "#d9562b",
        "sel_face": "#e0562a", "sel_edge": "#ff5a26", "sel_edge_rim": "#7a2a10", "sel_vertex": "#ff5a26",
        "sel_profile": "#ff5a26a0", "sel_profile_edge": "#ff5a26",
        "hover_edge": "#ffffff", "hover_edge_halo": p["bg"], "hover_profile": "#f2f1ef22", "hover_profile_edge": "#dddbd7",
        "manipulator": "#ff5a26", "rubber_band": "#ff5a26", "box_window": "#ff5a26", "chip": p["acc"],
        "origin_plane": "#a8a6a130", "origin_plane_edge": "#a8a6a1c8", "origin_plane_hover": "#ff5a2660",
        "origin_point": "#dddbd7", "construction_geom": "#9aa3ad", "construction_plane": "#9aa3ad38",
        "section_cap": "#77777d", "sketch_fixed": "#ffffff", "sketch_point": "#ffffff", "sketch_centerline": "#dddbd7",
        "file_rail": "#060607", "file_rail_ink": p["ink"], "file_rail_hover": p["surf"],
    })
    c.update({"icons.floor": "#47474d", "icons.fold": "#7d7b77", "icons.stripe": "#131316", "icons.marker_halo": "#0e0e1096"})
    icon = dict(artea_night["icon_palette"])
    icon.update({"ink": p["ink"], "line": "#dddbd7", "passive-1": "#c4c2be", "passive-2": "#96948f", "passive-3": "#6a6966",
                 "guide": "#a09e99", "solid": ["#ffc9b5", "#ff7a4d", p["acc"]]})
    borders = {role: {"width": 1, "color": colour} for role, colour in
               [("primary", "#3f3f46"), ("secondary", p["line"]), ("tertiary", "#26262b"), ("container", "#34343a"), ("control", "#3f3f46")]}
    return {
        "order": 2,
        "provenance": "Forma's own dark theme, in the Pro Creative design language (library.procreative.ro): its night ground with warm white and one orange accent",
        "base": "dark", "colors": c, "format": artea_night["format"], "name": "Pro Creative Night",
        "radii": RADII, "borders": borders, "icon_palette": icon,
    }


# --pc-radius-s / -m / -l, the tool panels' outer corner, and a full pill for 28-point controls.
RADII = {"radius_sm": 6, "radius_md": 12, "radius_lg": 20, "radius_xl": 26, "control_radius": 14, "sketch_mode_radius": 12}

for name, theme in (("procreative", light()), ("procreative-night", night())):
    (out / f"{name}.json").write_text(json.dumps(theme, indent=2, ensure_ascii=False) + "\n")
    print("wrote", name, len(theme["colors"]), "colours")
