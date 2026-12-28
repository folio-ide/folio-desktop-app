//! Presentation/application state for the Extensions bounded context.

use crate::extensions::syntax_theme::apply_folio_highlight_theme;
use crate::extensions::themes::{apply_named_or_mode_theme, user_themes_dir};
use crate::shell::FolioShell;
use folio_extensions::infrastructure::font_registry::FontCatalogEntry;
use folio_extensions::infrastructure::icon_theme_registry::{
    InstalledIconThemeVariant, LoadedIconTheme, ZedIconThemeExtension,
    discover_installed_icon_theme_ids, fetch_icon_theme_registry, install_icon_theme_package,
    list_installed_icon_theme_variants, load_installed_icon_theme, uninstall_icon_theme_package,
};
use folio_extensions::infrastructure::theme_registry::{
    ZedThemeExtension, discover_installed_theme_ids, fetch_theme_registry,
    install_zed_theme_package, uninstall_zed_theme_package,
};
use folio_settings::config::ThemePreference;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode, ThemeRegistry};
use gpui_kit::gpui::{App, ClickEvent, Context, Entity, Subscription, Window};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// State for Icon Theme registry, installed variants, active theme, and live hover preview.
pub(crate) struct IconThemeState {
    pub(crate) registry: Vec<ZedIconThemeExtension>,
    pub(crate) installed_ids: BTreeSet<String>,
    pub(crate) installed_variants: Vec<InstalledIconThemeVariant>,
    pub(crate) active: Option<LoadedIconTheme>,
    pub(crate) filter_input: Entity<InputState>,
    pub(crate) filter: String,
    pub(crate) _filter_sub: Subscription,
    pub(crate) only_installed: Option<bool>,
    pub(crate) refreshing: bool,
    pub(crate) installing_ids: BTreeSet<String>,
    pub(crate) recent_reactions: HashMap<String, (bool, Option<String>, std::time::Instant)>,
    pub(crate) status: Option<String>,
    pub(crate) pending_preview: Option<(Option<String>, Option<String>)>,
    pub(crate) pending_locked: bool,
}

impl IconThemeState {
    pub(crate) fn new(
        registry: Vec<ZedIconThemeExtension>,
        installed_ids: BTreeSet<String>,
        installed_variants: Vec<InstalledIconThemeVariant>,
        active: Option<LoadedIconTheme>,
        filter_input: Entity<InputState>,
        filter_sub: Subscription,
    ) -> Self {
        Self {
            registry,
            installed_ids,
            installed_variants,
            active,
            filter_input,
            filter: String::new(),
            _filter_sub: filter_sub,
            only_installed: None,
            refreshing: false,
            installing_ids: BTreeSet::new(),
            recent_reactions: HashMap::new(),
            status: None,
            pending_preview: None,
            pending_locked: false,
        }
    }
}

/// State for Fontsource font catalog, installed fonts, and live preview cache.
pub(crate) struct FontCatalogState {
    pub(crate) catalog: Vec<FontCatalogEntry>,
    pub(crate) installed_ids: BTreeSet<String>,
    pub(crate) installing_ids: BTreeSet<String>,
    pub(crate) filter_input: Entity<InputState>,
    pub(crate) filter: String,
    pub(crate) _filter_sub: Subscription,
    pub(crate) category_filter: Option<String>,
    pub(crate) only_installed: Option<bool>,
    pub(crate) refreshing: bool,
    pub(crate) status: Option<String>,
    pub(crate) selected_preview_id: Option<String>,
    pub(crate) preview_loaded_ids: HashSet<String>,
    pub(crate) preview_loading_id: Option<String>,
}

impl FontCatalogState {
    pub(crate) fn new(
        catalog: Vec<FontCatalogEntry>,
        installed_ids: BTreeSet<String>,
        filter_input: Entity<InputState>,
        filter_sub: Subscription,
    ) -> Self {
        Self {
            catalog,
            installed_ids,
            installing_ids: BTreeSet::new(),
            filter_input,
            filter: String::new(),
            _filter_sub: filter_sub,
            category_filter: None,
            only_installed: None,
            refreshing: false,
            status: None,
            selected_preview_id: None,
            preview_loaded_ids: HashSet::new(),
            preview_loading_id: None,
        }
    }
}

/// State for Zed color theme registry, installed themes, and filter.
pub(crate) struct ThemeRegistryState {
    pub(crate) registry: Vec<ZedThemeExtension>,
    pub(crate) installed_ids: BTreeSet<String>,
    pub(crate) filter_input: Entity<InputState>,
    pub(crate) filter: String,
    pub(crate) _filter_sub: Subscription,
    pub(crate) only_installed: Option<bool>,
    pub(crate) refreshing: bool,
    pub(crate) installing_ids: BTreeSet<String>,
    pub(crate) status: Option<String>,
}

impl ThemeRegistryState {
    pub(crate) fn new(
        registry: Vec<ZedThemeExtension>,
        installed_ids: BTreeSet<String>,
        filter_input: Entity<InputState>,
        filter_sub: Subscription,
    ) -> Self {
        Self {
            registry,
            installed_ids,
            filter_input,
            filter: String::new(),
            _filter_sub: filter_sub,
            only_installed: None,
            refreshing: false,
            installing_ids: BTreeSet::new(),
            status: None,
        }
    }
}

impl FolioShell {
    pub(crate) fn toggle_theme(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (next, pref) = if cx.theme().mode.is_dark() {
            (ThemeMode::Light, ThemePreference::Light)
        } else {
            (ThemeMode::Dark, ThemePreference::Dark)
        };
        self.config.general.theme = pref;
        self.config.general.theme_name = None;
        self.persist_config();
        Theme::change(next, Some(window), cx);
        self.apply_ui_typography_to_theme(cx);
        self.reload_active_icon_theme_for_appearance(cx);
        apply_folio_highlight_theme(cx, next == ThemeMode::Dark);
        Arc::make_mut(&mut self.typst_block_cache).clear();
        self.typst_block_lru.clear();
        if self.config.preview.auto_compile {
            self.refresh_preview_for_active(cx);
        }
        cx.notify();
    }

    pub(crate) fn preview_theme_live(
        &mut self,
        name: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mode = if let Some(n) = name
            && let Some(cfg) = ThemeRegistry::global(cx).themes().get(n).cloned()
        {
            cfg.mode
        } else if cx.theme().mode.is_dark() {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        self.pending_theme_preview = name.map(str::to_owned);
        apply_named_or_mode_theme(name, mode, Some(window), cx);
        self.apply_ui_typography_to_theme(cx);
        cx.notify();
    }

    pub(crate) fn revert_theme_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_theme_preview = None;
        self.pending_theme_locked = false;
        let saved_mode = match self.config.general.theme {
            ThemePreference::Light => ThemeMode::Light,
            ThemePreference::Dark => ThemeMode::Dark,
        };
        apply_named_or_mode_theme(
            self.config.general.theme_name.as_deref(),
            saved_mode,
            Some(window),
            cx,
        );
        self.apply_ui_typography_to_theme(cx);
        cx.notify();
    }

    pub(crate) fn confirm_theme_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.pending_theme_preview.take();
        self.pending_theme_locked = false;
        if let Some(name) = chosen {
            self.select_theme(Some(name), window, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn select_theme(
        &mut self,
        name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pending_theme_preview = None;
        self.pending_theme_locked = false;
        let mode = if let Some(ref n) = name
            && let Some(cfg) = ThemeRegistry::global(cx).themes().get(n.as_str()).cloned()
        {
            self.config.general.theme = if cfg.mode == ThemeMode::Dark {
                ThemePreference::Dark
            } else {
                ThemePreference::Light
            };
            cfg.mode
        } else if cx.theme().mode.is_dark() {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        self.config.general.theme_name = name;
        self.persist_config();
        apply_named_or_mode_theme(
            self.config.general.theme_name.as_deref(),
            mode,
            Some(window),
            cx,
        );
        self.apply_ui_typography_to_theme(cx);
        self.reload_active_icon_theme_for_appearance(cx);
        Arc::make_mut(&mut self.typst_block_cache).clear();
        self.typst_block_lru.clear();
        if self.config.preview.auto_compile {
            self.refresh_preview_for_active(cx);
        }
        cx.notify();
    }

    pub(crate) fn reload_active_icon_theme_for_appearance(&mut self, cx: &App) {
        let prefer_dark = cx.theme().mode.is_dark();
        let variant = self.config.general.icon_theme_variant.as_deref();
        self.icon_themes.active = self
            .config
            .general
            .icon_theme
            .as_deref()
            .and_then(|id| load_installed_icon_theme(id, variant, prefer_dark));
    }

    pub(crate) fn refresh_icon_theme_registry(&mut self, cx: &mut Context<Self>) {
        if self.icon_themes.refreshing {
            return;
        }
        self.icon_themes.refreshing = true;
        self.icon_themes.status = Some("Fetching Zed Icon Themes…".to_owned());
        self.ensure_lsp_animation_ticker(cx);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { fetch_icon_theme_registry() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.icon_themes.refreshing = false;
                match res {
                    Ok(exts) => {
                        shell.icon_themes.installed_ids = discover_installed_icon_theme_ids();
                        shell.icon_themes.status =
                            Some(format!("Loaded {} icon themes", exts.len()));
                        shell.icon_themes.registry = exts;
                    }
                    Err(err) => {
                        shell.icon_themes.status = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn install_icon_theme(
        &mut self,
        ext: ZedIconThemeExtension,
        activate_after: bool,
        cx: &mut Context<Self>,
    ) {
        let id = ext.id.clone();
        let name = ext.name.clone();
        if self.icon_themes.installing_ids.contains(&id) {
            return;
        }
        self.icon_themes.installing_ids.insert(id.clone());
        self.icon_themes.status = Some(format!("Installing {name}…"));
        self.ensure_lsp_animation_ticker(cx);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { install_icon_theme_package(&ext) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.icon_themes.installing_ids.remove(&id);
                match res {
                    Ok(_) => {
                        shell.icon_themes.installed_ids = discover_installed_icon_theme_ids();
                        shell.icon_themes.installed_variants = list_installed_icon_theme_variants();
                        shell.icon_themes.status = Some(format!("Installed {name}"));
                        shell
                            .icon_themes.recent_reactions
                            .insert(id.clone(), (true, None, std::time::Instant::now()));
                        if activate_after {
                            shell.select_icon_theme(Some(id), None, cx);
                        }
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        shell.icon_themes.status = Some(format!("Failed {name}: {msg}"));
                        shell
                            .icon_themes.recent_reactions
                            .insert(id, (false, Some(msg), std::time::Instant::now()));
                    }
                }
                shell.ensure_lsp_animation_ticker(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn refresh_theme_registry(&mut self, cx: &mut Context<Self>) {
        if self.themes.refreshing {
            return;
        }
        self.themes.refreshing = true;
        self.themes.status = Some("Fetching Zed Themes…".to_owned());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { fetch_theme_registry() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.themes.refreshing = false;
                let dir = user_themes_dir();
                match res {
                    Ok(exts) => {
                        shell.themes.installed_ids = discover_installed_theme_ids(&dir);
                        shell.themes.status =
                            Some(format!("Loaded {} theme packs from zed.dev", exts.len()));
                        shell.themes.registry = exts;
                    }
                    Err(err) => {
                        shell.themes.status = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn install_zed_theme(
        &mut self,
        ext: ZedThemeExtension,
        cx: &mut Context<Self>,
    ) {
        let id = ext.id.clone();
        let name = ext.name.clone();
        if self.themes.installing_ids.contains(&id) {
            return;
        }
        self.themes.installing_ids.insert(id.clone());
        self.themes.status = Some(format!("Installing {name}…"));
        cx.notify();
        let themes_dir = user_themes_dir();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { install_zed_theme_package(&ext, &themes_dir) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.themes.installing_ids.remove(&id);
                match res {
                    Ok((family_json, names)) => {
                        let _ = ThemeRegistry::global_mut(cx).load_themes_from_str(&family_json);
                        shell.themes.installed_ids = discover_installed_theme_ids(&user_themes_dir());
                        let summary = names.first().cloned().unwrap_or(name.clone());
                        shell.themes.status = Some(format!(
                            "Installed {name} ({} variants, e.g. {summary})",
                            names.len()
                        ));
                    }
                    Err(err) => {
                        shell.themes.status = Some(format!("Failed {name}: {err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn uninstall_zed_theme(&mut self, ext_id: &str, cx: &mut Context<Self>) {
        let dir = user_themes_dir();
        match uninstall_zed_theme_package(ext_id, &dir) {
            Ok(()) => {
                self.themes.installed_ids = discover_installed_theme_ids(&dir);
                self.themes.status = Some(format!("Removed theme pack {ext_id}"));
            }
            Err(err) => {
                self.themes.status = Some(format!("Remove failed: {err}"));
            }
        }
        cx.notify();
    }

    pub(crate) fn uninstall_icon_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Err(err) = uninstall_icon_theme_package(id) {
            let msg = err.to_string();
            self.icon_themes.status = Some(msg.clone());
            self.icon_themes.recent_reactions
                .insert(id.to_owned(), (false, Some(msg), std::time::Instant::now()));
        } else {
            self.icon_themes.installed_ids.remove(id);
            self.icon_themes.installed_variants = list_installed_icon_theme_variants();
            if self.config.general.icon_theme.as_deref() == Some(id) {
                self.config.general.icon_theme = None;
                self.config.general.icon_theme_variant = None;
                self.icon_themes.active = None;
                self.persist_config();
            }
            self.icon_themes.status = Some(format!("Removed {id}"));
            self.icon_themes.recent_reactions.insert(
                id.to_owned(),
                (true, Some("Removed".to_owned()), std::time::Instant::now()),
            );
        }
        self.ensure_lsp_animation_ticker(cx);
        cx.notify();
    }

    pub(crate) fn preview_icon_theme_live(
        &mut self,
        ext_id: Option<&str>,
        variant: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let prefer_dark = cx.theme().mode.is_dark();
        self.icon_themes.pending_preview =
            Some((ext_id.map(str::to_owned), variant.map(str::to_owned)));
        self.icon_themes.active =
            ext_id.and_then(|id| load_installed_icon_theme(id, variant, prefer_dark));
        cx.notify();
    }

    pub(crate) fn revert_icon_theme_preview(&mut self, cx: &mut Context<Self>) {
        self.icon_themes.pending_preview = None;
        self.icon_themes.pending_locked = false;
        self.reload_active_icon_theme_for_appearance(cx);
        cx.notify();
    }

    pub(crate) fn confirm_icon_theme_preview(&mut self, cx: &mut Context<Self>) {
        self.icon_themes.pending_locked = false;
        if let Some((ext_id, variant)) = self.icon_themes.pending_preview.take() {
            self.select_icon_theme(ext_id, variant, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn select_icon_theme(
        &mut self,
        id: Option<String>,
        variant: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.icon_themes.pending_preview = None;
        self.icon_themes.pending_locked = false;
        self.config.general.icon_theme = id;
        self.config.general.icon_theme_variant = variant;
        self.reload_active_icon_theme_for_appearance(cx);
        self.persist_config();
        cx.notify();
    }
}
