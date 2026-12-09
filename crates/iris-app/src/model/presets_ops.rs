//! Unified built-in and custom workspace preset orchestration on [`super::AppModel`].

use std::time::Instant;

use iris_core::player::Command;
use iris_core::preset::{PresetCaptureScope, PresetLayout, WorkspacePreset};

use super::AppModel;
use crate::events::PluginBatchOutcome;
use crate::playback::SessionPort;
use crate::workbench::{PresetSwitchStep, WorkbenchDomainChanges};

/// Complete outcome of switching to (or reapplying / falling back) a workspace preset.
#[derive(Debug)]
pub struct PresetSwitchOutcome {
    pub active_preset_id: String,
    pub active_preset_name: String,
    pub cleared_sidebar_plugins: Vec<String>,
    pub command_errors: Vec<anyhow::Error>,
    pub plugin_outcome: PluginBatchOutcome,
    pub workbench: WorkbenchDomainChanges,
}

/// Combined outcome of saving current state as a new custom preset and activating it.
#[derive(Debug)]
pub struct PresetSaveOutcome {
    pub saved_id: String,
    pub saved_name: String,
    pub switched: PresetSwitchOutcome,
}

/// Combined outcome of deleting a custom preset (including fallback switch when active).
#[derive(Debug)]
pub struct PresetDeleteOutcome {
    pub deleted_id: String,
    pub workbench: WorkbenchDomainChanges,
    pub fallback_switch: Option<PresetSwitchOutcome>,
}

impl<S> AppModel<S> {
    /// Returns the unified ordered list of all available presets:
    /// Built-in → user Custom presets.
    pub fn all_presets(&self) -> Vec<WorkspacePreset> {
        let mut out: Vec<WorkspacePreset> = self
            .workbench
            .presets()
            .list()
            .iter()
            .filter(|p| p.is_builtin())
            .cloned()
            .collect();
        out.extend(self.workbench.presets().custom_presets());
        out
    }

    /// Resolves any preset by canonical ID (built-in or custom slug).
    pub fn find_preset(&self, id: &str) -> Option<WorkspacePreset> {
        self.workbench.presets().get(id).cloned()
    }

    /// Returns the next preset ID in cycle order across Built-in → Custom presets.
    pub fn next_preset_id(&self) -> String {
        let mut ids: Vec<String> = self
            .workbench
            .presets()
            .list()
            .iter()
            .filter(|p| p.is_builtin())
            .map(|p| p.id.clone())
            .collect();
        ids.extend(
            self.workbench
                .presets()
                .list()
                .iter()
                .filter(|p| p.is_custom())
                .map(|p| p.id.clone()),
        );
        if ids.is_empty() {
            return "default".into();
        }
        let cur = self.workbench.settings.active_preset.as_str();
        let next_ix = ids
            .iter()
            .position(|id| id == cur)
            .map_or(0, |ix| (ix + 1) % ids.len());
        ids.swap_remove(next_ix)
    }

    /// Returns whether the active non-default preset has been manually tweaked since activation.
    pub fn is_preset_modified(&self) -> bool {
        self.workbench.is_preset_modified()
    }

    /// Returns the active preset's canonical display name if present in the catalog.
    pub fn active_preset_display_name(&self) -> Option<String> {
        let id = self.workbench.settings.active_preset.as_str();
        self.workbench.presets().get(id).map(|p| p.name.clone())
    }

    /// Updates a custom preset's display name and description.
    pub fn rename_custom_preset(
        &mut self,
        id: &str,
        name: &str,
        description: &str,
    ) -> Result<bool, String> {
        self.workbench.rename_custom_preset(id, name, description)
    }
}

impl<S: SessionPort> AppModel<S> {
    pub(super) fn capture_current_layout_snap(
        &self,
        window_size: Option<(f32, f32)>,
    ) -> PresetLayout {
        let st = self.playback.session().state();
        let active_source = None;
        PresetLayout {
            sidebar_mode: self.catalog.sidebar_mode(),
            window_size,
            speed: st.speed,
            aspect: st.aspect,
            active_source,
        }
    }

    pub(super) fn finish_preset_switch_step(
        &mut self,
        _target_id: &str,
        target_name: String,
        mut step: PresetSwitchStep,
        _send_exit_event: bool,
        _now: Instant,
    ) -> PresetSwitchOutcome {
        let plugin_outcome = PluginBatchOutcome::default();
        let mut command_errors = Vec::new();

        // Reconcile active visual theme; plugin themes no longer exist, so an invalid
        // persisted theme falls back to the preset baseline or Graphite.
        let theme_id = self.workbench.settings.theme_id.clone();
        if self.plugins.select_theme(&theme_id).is_err() {
            let baseline_theme = self.workbench.baseline_settings().theme_id.clone();
            let fallback = if baseline_theme != theme_id
                && self.plugins.select_theme(&baseline_theme).is_ok()
            {
                baseline_theme
            } else {
                let _ = self.plugins.select_theme("graphite");
                "graphite".to_owned()
            };
            log::warn!(
                "preset theme `{theme_id}` rejected or unavailable; falling back to `{fallback}`"
            );
            self.workbench.fallback_rejected_preset_theme(&fallback);
            step.changes.theme_changed = true;
        }

        // 4. Push updated playback settings, speed, and aspect onto the live playback session.
        let active_settings = self.workbench.settings.clone();
        self.playback.session_mut().apply_settings(&active_settings);
        if let Some(speed) = step.transition.speed
            && let Err(err) = self
                .playback
                .session_mut()
                .execute(Command::SetSpeed(speed))
        {
            command_errors.push(err);
        }
        if let Some(aspect) = step.transition.aspect
            && let Err(err) = self
                .playback
                .session_mut()
                .execute(Command::SetAspect(aspect))
        {
            command_errors.push(err);
        }

        if step.transition.restore_local_source {
            self.browse_local_source();
        }
        if let Some(mode) = step.transition.sidebar_mode {
            self.set_sidebar_mode(mode);
        }

        PresetSwitchOutcome {
            active_preset_id: self.workbench.settings.active_preset.clone(),
            active_preset_name: target_name,
            cleared_sidebar_plugins: Vec::new(),
            command_errors,
            plugin_outcome,
            workbench: step.changes,
        }
    }

    fn switch_to_resolved_preset_inner(
        &mut self,
        id: &str,
        target: Option<&WorkspacePreset>,
        window_size: Option<(f32, f32)>,
        now: Instant,
    ) -> PresetSwitchOutcome {
        let target_name = target.map_or_else(
            || {
                self.active_locale
                    .pick("默认工作区", "Default Workspace")
                    .to_owned()
            },
            |p| p.name.clone(),
        );
        let current_layout = self.capture_current_layout_snap(window_size);
        let step = self
            .workbench
            .switch_to_resolved_preset(id, target, current_layout);
        self.finish_preset_switch_step(id, target_name, step, true, now)
    }

    /// Switches to any built-in, plugin, or custom workspace preset by canonical ID.
    pub fn switch_preset(
        &mut self,
        id: &str,
        window_size: Option<(f32, f32)>,
        now: Instant,
    ) -> Option<PresetSwitchOutcome> {
        let target = if id == "default" {
            None
        } else {
            Some(self.find_preset(id)?)
        };
        Some(self.switch_to_resolved_preset_inner(id, target.as_ref(), window_size, now))
    }

    /// Reapplies the currently active preset cleanly (discarding transient tweaks while
    /// keeping the clean personal baseline intact).
    pub fn reapply_active_preset(
        &mut self,
        window_size: Option<(f32, f32)>,
        now: Instant,
    ) -> Option<PresetSwitchOutcome> {
        let id = self.workbench.settings.active_preset.clone();
        self.switch_preset(&id, window_size, now)
    }

    /// Captures live workspace state into a new custom preset, saves `presets.json`,
    /// and switches onto the newly saved preset.
    pub fn save_current_as_preset(
        &mut self,
        name: String,
        description: String,
        scope: PresetCaptureScope,
        default_name: &str,
        window_size: Option<(f32, f32)>,
        now: Instant,
    ) -> Result<PresetSaveOutcome, String> {
        let layout_snap = self.capture_current_layout_snap(window_size);
        let saved = self.workbench.capture_and_save_custom_preset(
            name,
            description,
            scope,
            default_name,
            &layout_snap,
        )?;
        let switched = self
            .switch_preset(&saved.saved_id, window_size, now)
            .ok_or_else(|| "saved preset could not be activated".to_owned())?;
        Ok(PresetSaveOutcome {
            saved_id: saved.saved_id,
            saved_name: saved.saved_name,
            switched,
        })
    }

    /// Updates an existing custom preset's sparse patches from current live state.
    pub fn update_preset_from_current(
        &mut self,
        id: &str,
        scope: PresetCaptureScope,
        window_size: Option<(f32, f32)>,
    ) -> Result<Option<WorkbenchDomainChanges>, String> {
        let layout_snap = self.capture_current_layout_snap(window_size);
        self.workbench.update_custom_preset(id, scope, &layout_snap)
    }

    /// Clones any built-in, plugin, or custom preset into a new editable custom preset
    /// and switches to it.
    pub fn duplicate_preset_as_custom(
        &mut self,
        source_id: &str,
        new_name: &str,
        window_size: Option<(f32, f32)>,
        now: Instant,
    ) -> Result<PresetSaveOutcome, String> {
        let source = self
            .find_preset(source_id)
            .ok_or_else(|| format!("preset `{source_id}` not found"))?;
        let saved = self
            .workbench
            .duplicate_preset_as_custom(&source, new_name)?;
        let switched = self
            .switch_preset(&saved.saved_id, window_size, now)
            .ok_or_else(|| "duplicated preset could not be activated".to_owned())?;
        Ok(PresetSaveOutcome {
            saved_id: saved.saved_id,
            saved_name: saved.saved_name,
            switched,
        })
    }

    /// Deletes a custom preset; falls back cleanly to `"default"` if it was currently active.
    pub fn delete_custom_preset(
        &mut self,
        id: &str,
        window_size: Option<(f32, f32)>,
        now: Instant,
    ) -> Result<Option<PresetDeleteOutcome>, String> {
        let Some(step) = self.workbench.delete_custom_preset(id)? else {
            return Ok(None);
        };
        let fallback_switch = if step.was_active {
            self.switch_preset("default", window_size, now)
        } else {
            None
        };
        Ok(Some(PresetDeleteOutcome {
            deleted_id: step.deleted_id,
            workbench: step.changes,
            fallback_switch,
        }))
    }

    /// Reconciles a deferred startup preset once its definition becomes available.
    pub fn reconcile_plugin_presets(
        &mut self,
        window_size: Option<(f32, f32)>,
        now: Instant,
    ) -> Option<PresetSwitchOutcome> {
        let wanted = self.workbench.pending_startup_preset.clone()?;
        if let Some(preset) = self.find_preset(&wanted) {
            let initial_layout = self.capture_current_layout_snap(window_size);
            let step = self
                .workbench
                .apply_resolved_startup_preset(&preset, initial_layout);
            return Some(self.finish_preset_switch_step(&wanted, preset.name, step, false, now));
        }
        self.workbench.pending_startup_preset = None;
        self.switch_preset("default", window_size, now)
    }
}
