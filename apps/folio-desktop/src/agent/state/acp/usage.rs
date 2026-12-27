//! Presentation/application state for the Agent bounded context.

use crate::shell::FolioShell;
use folio_extensions::infrastructure::acp_registry::{
    fetch_antigravity_usage, resolve_installed_acp_command,
};
use gpui_kit::gpui::Context;


impl FolioShell {
    pub(crate) fn refresh_acp_usage(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        if agent_id != "antigravity-acp" {
            return;
        }
        let Some(agent) = self
            .agent_panel
            .acp_registry
            .iter()
            .find(|a| a.id == agent_id)
            .cloned()
        else {
            return;
        };
        let Some(cmd) = resolve_installed_acp_command(&agent) else {
            return;
        };
        self.agent_panel.acp_quota_loading = true;
        crate::shell::async_task::spawn_blocking(
            cx,
            move || fetch_antigravity_usage(&cmd.program),
            |shell, snapshot, _| {
                shell.agent_panel.acp_quota_loading = false;
                if let Some(snap) = snapshot {
                    shell.agent_panel.acp_quota = Some(snap);
                }
            },
        );
    }

    pub(crate) fn pick_acp_additional_directory(cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(dir) = paths.into_iter().next()
            {
                let _ = this.update(cx, |shell, cx| {
                    let s = dir.to_string_lossy().into_owned();
                    if !shell.config.agent.additional_directories.contains(&s) {
                        shell.config.agent.additional_directories.push(s);
                        shell.persist_config();
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

}
