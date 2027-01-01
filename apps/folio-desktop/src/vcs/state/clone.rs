//! State machine and async cancelable runner for US069 ("Bring a project from GitHub").

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use folio_vcs::{
    CloneErrorKind, CloneProgress, clone_repository_with_progress, infer_repo_name,
    is_folio_project, suggest_free_dir,
};
use gpui_kit::component::input::InputState;
use gpui_kit::gpui::{AppContext as _, ClickEvent, Context, Entity, Window};

use crate::shell::FolioShell;

/// Active step/notification state of the US069 clone flow.
#[derive(Debug, Clone, Default)]
pub(crate) enum ClonePhase {
    #[default]
    Idle,
    /// Input form for URL + destination folder (with optional collision suggestion).
    Form {
        collision_suggestion: Option<String>,
        inline_error: Option<String>,
    },
    /// Download in progress with live object count and cancel button.
    Cloning {
        repo_name: String,
        progress: Option<CloneProgress>,
    },
    /// Private repository requires GitHub sign-in (Device Flow instructions).
    AuthRequired {
        repo_name: String,
        message: String,
    },
    /// Authenticated account lacks access (`403` / denied).
    AccessDenied {
        repo_name: String,
        message: String,
    },
    /// Network interruption or failure (partial directory already cleaned up).
    Failed {
        repo_name: String,
        message: String,
        is_network: bool,
    },
    /// Clone succeeded, but target lacks `.folio/config.toml` or `doc.toml`.
    NonFolioProject {
        repo_path: PathBuf,
        repo_name: String,
    },
    /// Clone succeeded and target is a valid Folio project ready to open.
    ReadyToOpen {
        repo_path: PathBuf,
        repo_name: String,
    },
}

/// Self-contained UI & task state for cloning repositories in Home → Projects.
#[derive(Default)]
pub(crate) struct CloneState {
    pub phase: ClonePhase,
    pub url_input: Option<Entity<InputState>>,
    pub dest_parent: Option<PathBuf>,
    pub folder_name_override: Option<String>,
    pub last_url: String,
    pub last_dest: Option<PathBuf>,
    cancel_flag: Option<Arc<AtomicBool>>,
}

impl CloneState {
    pub fn is_active(&self) -> bool {
        !matches!(self.phase, ClonePhase::Idle)
    }
}

impl FolioShell {
    /// Opens the "Bring from GitHub" dialog inside Home → Projects.
    pub(crate) fn open_clone_dialog(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = self.t(&LocalizedMessage::new(keys::CLONE_URL_PLACEHOLDER));
        let url_input = self.clone_state.url_input.clone().unwrap_or_else(|| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            self.clone_state.url_input = Some(input.clone());
            input
        });
        if self.clone_state.dest_parent.is_none() {
            let fallback = self
                .config
                .general
                .recent_workspaces
                .first()
                .and_then(|p| p.parent().map(PathBuf::from))
                .or_else(dirs::document_dir)
                .or_else(dirs::home_dir)
                .unwrap_or_else(|| PathBuf::from("."));
            self.clone_state.dest_parent = Some(fallback);
        }
        self.clone_state.folder_name_override = None;
        self.clone_state.phase = ClonePhase::Form {
            collision_suggestion: None,
            inline_error: None,
        };
        url_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        cx.notify();
    }

    pub(crate) fn close_clone_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(flag) = self.clone_state.cancel_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.clone_state.phase = ClonePhase::Idle;
        cx.notify();
    }

    pub(crate) fn pick_clone_parent_dir(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(
                self.t(&LocalizedMessage::new(keys::CLONE_DEST_LABEL))
                    .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(dir) = paths.into_iter().next()
            {
                let _ = this.update(cx, |shell, cx| {
                    shell.clone_state.dest_parent = Some(dir);
                    if matches!(shell.clone_state.phase, ClonePhase::Form { .. }) {
                        shell.clone_state.phase = ClonePhase::Form {
                            collision_suggestion: None,
                            inline_error: None,
                        };
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn use_suggested_clone_name(
        &mut self,
        suggested: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clone_state.folder_name_override = Some(suggested);
        self.start_clone(window, cx);
    }

    pub(crate) fn start_clone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self
            .clone_state
            .url_input
            .as_ref()
            .map(|i| i.read(cx).value().trim().to_owned())
            .unwrap_or_default();
        let Some(base_name) = infer_repo_name(&url) else {
            self.clone_state.phase = ClonePhase::Form {
                collision_suggestion: None,
                inline_error: Some("Enter a valid Git repository URL".to_owned()),
            };
            cx.notify();
            return;
        };
        let parent = self
            .clone_state
            .dest_parent
            .clone()
            .or_else(dirs::document_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let folder_name = self
            .clone_state
            .folder_name_override
            .clone()
            .unwrap_or_else(|| base_name.clone());
        let dest = parent.join(&folder_name);

        if dest.exists() {
            let suggestion = suggest_free_dir(&parent, &base_name);
            let suggested_name = suggestion
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| format!("{base_name}-2"));
            self.clone_state.phase = ClonePhase::Form {
                collision_suggestion: Some(suggested_name),
                inline_error: Some(
                    self.t(&LocalizedMessage::new(keys::CLONE_DEST_EXISTS))
                        .to_string(),
                ),
            };
            cx.notify();
            return;
        }

        self.launch_clone_task(url, dest, folder_name, window, cx);
    }

    pub(crate) fn retry_clone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.clone_state.last_url.clone();
        let Some(dest) = self.clone_state.last_dest.clone() else {
            self.open_clone_dialog(&ClickEvent::default(), window, cx);
            return;
        };
        let repo_name = dest
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "project".to_owned());
        self.launch_clone_task(url, dest, repo_name, window, cx);
    }

    pub(crate) fn cancel_clone(&mut self, cx: &mut Context<Self>) {
        if let Some(flag) = self.clone_state.cancel_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.clone_state.phase = ClonePhase::Idle;
        cx.notify();
    }

    fn launch_clone_task(
        &mut self,
        url: String,
        dest: PathBuf,
        repo_name: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cancel = Arc::new(AtomicBool::new(false));
        self.clone_state.cancel_flag = Some(Arc::clone(&cancel));
        self.clone_state.last_url = url.clone();
        self.clone_state.last_dest = Some(dest.clone());
        self.clone_state.folder_name_override = None;
        self.clone_state.phase = ClonePhase::Cloning {
            repo_name: repo_name.clone(),
            progress: None,
        };
        cx.notify();

        let (prog_tx, prog_rx) = mpsc::channel::<CloneProgress>();
        let (done_tx, done_rx) = mpsc::channel();
        let dest_thread = dest.clone();

        std::thread::spawn(move || {
            let result = clone_repository_with_progress(&url, &dest_thread, &cancel, |p| {
                let _ = prog_tx.send(p);
            });
            let _ = done_tx.send(result);
        });

        cx.spawn(async move |this, cx| {
            loop {
                let mut latest: Option<CloneProgress> = None;
                while let Ok(p) = prog_rx.try_recv() {
                    latest = Some(p);
                }
                if let Some(progress) = latest {
                    let _ = this.update(cx, |shell, cx| {
                        if let ClonePhase::Cloning { repo_name, .. } = &shell.clone_state.phase {
                            let name = repo_name.clone();
                            shell.clone_state.phase = ClonePhase::Cloning {
                                repo_name: name,
                                progress: Some(progress),
                            };
                            cx.notify();
                        }
                    });
                }

                if let Ok(result) = done_rx.try_recv() {
                    let _ = this.update(cx, |shell, cx| {
                        shell.clone_state.cancel_flag = None;
                        match result {
                            Ok(()) => {
                                if is_folio_project(&dest) {
                                    shell.clone_state.phase = ClonePhase::ReadyToOpen {
                                        repo_path: dest.clone(),
                                        repo_name: repo_name.clone(),
                                    };
                                } else {
                                    shell.clone_state.phase = ClonePhase::NonFolioProject {
                                        repo_path: dest.clone(),
                                        repo_name: repo_name.clone(),
                                    };
                                }
                            }
                            Err(err) => match err.kind {
                                CloneErrorKind::Cancelled => {
                                    shell.clone_state.phase = ClonePhase::Idle;
                                }
                                CloneErrorKind::AuthRequired => {
                                    shell.clone_state.phase = ClonePhase::AuthRequired {
                                        repo_name: repo_name.clone(),
                                        message: err.message,
                                    };
                                }
                                CloneErrorKind::AccessDenied => {
                                    shell.clone_state.phase = ClonePhase::AccessDenied {
                                        repo_name: repo_name.clone(),
                                        message: err.message,
                                    };
                                }
                                CloneErrorKind::Network => {
                                    shell.clone_state.phase = ClonePhase::Failed {
                                        repo_name: repo_name.clone(),
                                        message: err.message,
                                        is_network: true,
                                    };
                                }
                                CloneErrorKind::TargetExists
                                | CloneErrorKind::InvalidUrl
                                | CloneErrorKind::Other => {
                                    shell.clone_state.phase = ClonePhase::Failed {
                                        repo_name: repo_name.clone(),
                                        message: err.message,
                                        is_network: false,
                                    };
                                }
                            },
                        }
                        cx.notify();
                    });
                    break;
                }

                cx.background_executor()
                    .timer(Duration::from_millis(90))
                    .await;
            }
        })
        .detach();
    }

    pub(crate) fn open_cloned_as_is(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = match &self.clone_state.phase {
            ClonePhase::NonFolioProject { repo_path, .. }
            | ClonePhase::ReadyToOpen { repo_path, .. } => Some(repo_path.clone()),
            _ => None,
        };
        if let Some(path) = path {
            self.clone_state.phase = ClonePhase::Idle;
            self.load_workspace(&path, window, cx);
        }
    }

    pub(crate) fn adapt_cloned_to_style(&mut self, cx: &mut Context<Self>) {
        if let ClonePhase::NonFolioProject { repo_path, .. } = &self.clone_state.phase {
            let path = repo_path.clone();
            let scan = folio_agent::application::migration::scan_folder_for_conversion(&path);
            self.clone_state.phase = ClonePhase::Idle;
            self.convert_folder_path = Some(path);
            self.convert_folder_scan = Some(scan);
            self.open_convert_folder_view(cx);
        }
    }
}
