use super::*;

impl App {
    pub(super) fn redraw(&mut self) {
        #[cfg(target_os = "linux")]
        let frame_start = {
            self.wayland_lead.callback();
            Instant::now()
        };
        #[cfg(feature = "profiling")]
        let recording = crate::frame_recorder::begin();
        let mut frame_measurement = crate::telemetry::span("frame", "redraw.cpu");
        #[cfg(feature = "profiling")]
        let frame_span = tracing::trace_span!(
            target: "plico::perf",
            "frame",
            window_id = %self.window_key,
            node_count = tracing::field::Empty,
            build_ms = tracing::field::Empty,
            declaration_ms = tracing::field::Empty,
            sync_ms = tracing::field::Empty,
            backend_ms = tracing::field::Empty,
            scene_ms = tracing::field::Empty,
            present_ms = tracing::field::Empty,
        );
        #[cfg(feature = "profiling")]
        let _frame_guard = frame_span.enter();
        if !self.recover_gpu(Instant::now()) {
            return;
        }
        self.drain_embedded_view_tab_exits();
        let resized = self
            .state
            .as_mut()
            .is_some_and(|shell| shell.sync_surface_size());
        // UIKit signals safe-area changes with a redraw, without resizing.
        if resized || cfg!(target_os = "ios") {
            self.sync_window_metrics();
        }
        let Some(shell) = self.state.as_mut() else {
            return;
        };
        let platform_semantics = shell.accessibility.prepare_frame();
        self.source
            .set_semantics_enabled(self.force_semantics || platform_semantics);
        for action in shell.accessibility.take_actions() {
            if let Err(source) = self.source.prepare_for_event(&mut shell.tcx) {
                crate::telemetry::report_error(
                    "accessibility event preparation rejected",
                    &crate::Error::Frame { source },
                );
                break;
            }
            embedded_views::dispatch_semantic_action(
                self.source.as_mut(),
                self.embedded_views.as_mut(),
                action,
            );
        }
        let embedded_geometry = self.embedded_views.as_mut().map(|views| {
            views.sync_registration(self.source.as_mut());
            (shell.content_offset(), shell.scale_factor(), shell.size())
        });
        let (node_count, build_frame_ms, scene_ms) =
            match Self::build(shell, self.source.as_mut(), frame_measurement.id()) {
                Ok(frame) => frame,
                Err(error) => {
                    crate::telemetry::report_error("frame construction rejected", &error);
                    if let Some(request) = self.source.take_screenshot_request() {
                        self.source
                            .complete_screenshot(&request.path, Err(error.to_string()));
                    }
                    if shell.initial_show_pending() {
                        self.fail_initial_frame(error);
                    }
                    return;
                }
            };
        let text_stats = shell.tcx.take_text_stats();
        self.frame_stats.text = text_stats;
        frame_measurement.text_sample(text_stats);
        let embedded_frame =
            embedded_geometry.map(|geometry| (geometry, self.source.composited_embedded_views()));
        let base_color = self.source.base_color();
        self.update_ime_state();
        // Immediate views may produce actions while consuming events during build.
        self.drain_effects();
        self.sync_pointer_cursor();
        let Some(shell) = self.state.as_mut() else {
            return;
        };
        let content_offset = shell.content_offset();
        shell
            .accessibility
            .set_snapshot_with_offset(self.source.semantic_snapshot(), content_offset);
        shell
            .accessibility
            .queue_announcements(self.source.take_accessibility_announcements());
        if let Some(hud) = &self.inline_hud {
            let (width, height) = shell.logical_size();
            let scale = shell.scale_factor();
            hud.paint(
                &mut shell.scene,
                &mut shell.tcx,
                self.frame_stats,
                [width, height],
                scale,
            );
        }
        let base_color = shell.prepare_window_frame(base_color);
        let captured = if let Some(mut request) = self.source.take_screenshot_request() {
            let (width, height) = shell.size();
            let result = shell
                .renderer
                .capture(&shell.scene, width, height, base_color)
                .and_then(|image| {
                    crate::renderer::write_png_file(&image, &mut request.file, &request.path)
                })
                .map(|_| request.path.clone())
                .map_err(|error| error.to_string());
            drop(request.file);
            self.source.complete_screenshot(&request.path, result);
            true
        } else {
            false
        };
        // AppKit can request redraws for an occluded view, and asynchronous
        // services can wake hidden windows. Keep declarations, host actions,
        // semantics and explicit captures above alive, but do not reacquire a
        // drawable or rebuild trimmed GPU caches just to present out of sight.
        // Hidden startup still needs its first frame before ready-to-show.
        if self.lifecycle.presence() != WindowPresence::Visible
            || self.window_metrics.occluded && !shell.initial_show_pending()
        {
            if let Some(views) = &mut self.embedded_views {
                views.hide();
                if views.sync_tab_stops(self.source.as_mut()) {
                    shell.publish_semantics(self.source.semantic_snapshot());
                }
            }
            shell.animation_frame_ready(false);
            if captured {
                // Explicit capture may recreate the offscreen/readback targets
                // after idle trim; it must not leave them pinned out of sight.
                shell.trim_gpu_cache();
            }
            self.present_retry_pending = false;
            self.skipped_present_deadline = None;
            return;
        }
        if let Some((geometry, _)) = &embedded_frame {
            let actual = shell.window().surface_size();
            if actual.width == 0 || actual.height == 0 {
                return;
            }
            if *geometry != (content_offset, shell.scale_factor(), shell.size())
                || (actual.width, actual.height) != geometry.2
            {
                shell.window().request_redraw();
                return;
            }
        }
        #[cfg(all(target_os = "linux", feature = "wgpu"))]
        shell
            .renderer
            .set_wayland_frame_lead(self.wayland_lead.pipelined);
        #[cfg(all(feature = "profiling", feature = "wgpu"))]
        if let Some(frame) = &recording {
            shell.renderer.begin_frame_probe(frame.id);
        }
        let t2 = Instant::now();
        let presented = {
            #[cfg(feature = "profiling")]
            let span = tracing::trace_span!(target: "plico::perf", "frame.present");
            #[cfg(feature = "profiling")]
            let _guard = span.enter();
            let mut phase = crate::telemetry::span("frame", "present.cpu");
            phase.attribute("parent", frame_measurement.id());
            shell.present(base_color)
        };
        #[cfg(all(feature = "profiling", feature = "wgpu"))]
        let surface = recording.as_ref().map(|_| shell.renderer.end_frame_probe());
        if let Some(views) = &mut self.embedded_views
            && let Some(((offset, scale, _), placements)) = embedded_frame
        {
            // An unchanged-pixels skip also accepts this geometry.
            if views.finish_frame(presented, placements, offset, scale) {
                if views.occludes_parent_drawable() {
                    shell.invalidate_presentation();
                }
                if views.sync_tab_stops(self.source.as_mut()) {
                    shell.publish_semantics(self.source.semantic_snapshot());
                }
            }
        }
        if let Some(message) = shell.initial_show_error() {
            if shell.renderer.device_lost() {
                shell.window().request_redraw();
                return;
            }
            // A failed hidden startup must not become an invisible animation
            // loop continually submitting work (e.g. after a GPU wait timeout).
            self.fail_initial_frame(crate::Error::Renderer { message });
            return;
        }
        let present_end = Instant::now();
        let present_ms = ms(present_end - t2);
        let present_skipped = shell.present_skipped();
        if presented
            && !present_skipped
            && let Some(hud) = &mut self.inline_hud
        {
            hud.begin_frame(Instant::now());
        }
        #[cfg(target_os = "linux")]
        let sample = shell.renderer.wayland_presentation();
        let refresh_rate = std::cell::LazyCell::new(|| {
            shell
                .window()
                .current_monitor()
                .and_then(|m| m.current_video_mode())
                .and_then(|mode| mode.refresh_rate_millihertz())
                .map(|rate| f64::from(rate.get()) / 1000.)
        });
        let refresh_interval =
            || std::time::Duration::from_secs_f64(1. / refresh_rate.unwrap_or(60.));
        self.frame_stats.display_refresh_hz = self
            .source
            .wants_display_refresh_rate()
            .then(|| *refresh_rate)
            .flatten();
        self.skipped_present_deadline =
            present_skipped.then(|| Instant::now() + refresh_interval());
        #[cfg(target_os = "linux")]
        if shell.renderer.uses_wayland_clock() {
            if presented && !present_skipped && !resized {
                self.wayland_lead
                    .arm(frame_start, Instant::now(), *refresh_rate, sample);
            }
            // Preserve the stable input extrapolation horizon when a callback
            // and a pipelined frame alternate within the refresh cycle.
            self.source.set_presentation_lead(
                refresh_rate.map_or(std::time::Duration::ZERO, |hz| {
                    std::time::Duration::from_secs_f64(0.5 / hz.max(60.))
                }),
            );
        }
        #[cfg(feature = "profiling")]
        frame_span.record("node_count", node_count as u64);
        #[cfg(feature = "profiling")]
        frame_span.record("build_ms", build_frame_ms);
        #[cfg(feature = "profiling")]
        let source_sample = {
            let mut sample = FrameStats::default();
            self.source.augment_frame_stats(&mut sample);
            sample
        };
        #[cfg(feature = "profiling")]
        frame_span.record("declaration_ms", source_sample.sample_declaration_ms);
        #[cfg(feature = "profiling")]
        frame_span.record("sync_ms", source_sample.sample_sync_ms);
        #[cfg(feature = "profiling")]
        frame_span.record("backend_ms", source_sample.sample_backend_ms);
        #[cfg(feature = "profiling")]
        frame_span.record("scene_ms", scene_ms);
        #[cfg(feature = "profiling")]
        frame_span.record("present_ms", present_ms);
        let budget = (presented && !present_skipped)
            .then(|| shell.frame_budget())
            .flatten();
        #[cfg(feature = "profiling")]
        if let Some(frame) = recording {
            #[cfg(feature = "wgpu")]
            let surface = surface.expect("probed recorded frame");
            // SurfaceResized normally updates shell geometry before redraw.
            #[cfg(feature = "wgpu")]
            let resized = resized || surface.resized;
            crate::frame_recorder::cpu(crate::frame_recorder::Cpu {
                frame_id: frame.id,
                window: self.window_key.into_packed(),
                start_us: frame.start_us,
                redraw_ms: ms(present_end - frame.start),
                resized,
                presented: presented && !present_skipped,
                node_count,
                build_ms: build_frame_ms,
                scene_ms,
                present_ms,
                #[cfg(feature = "wgpu")]
                scene_prepare_ms: surface.scene_prepare_ms,
                #[cfg(feature = "wgpu")]
                queue_present_ms: surface.queue_present_ms,
                #[cfg(feature = "wgpu")]
                acquire_ms: surface.acquire_ms,
                #[cfg(feature = "wgpu")]
                surface_configure_ms: surface.surface_configure_ms,
                #[cfg(feature = "wgpu")]
                pipeline_create_ms: surface.pipeline_create_ms,
                #[cfg(feature = "wgpu")]
                present_mode: surface.present_mode,
                budget: budget.map(|b| crate::frame_recorder::Budget {
                    prepare_ms: b.prepare_ms,
                    upload_ms: b.upload_ms,
                    encode_ms: b.encode_ms,
                    submit_ms: b.submit_ms,
                    upload_bytes: b.upload_bytes,
                    draw_calls: b.draw_calls,
                    passes: b.passes,
                    layer_bytes: b.layer_bytes,
                }),
            });
        }
        #[cfg(feature = "profiling")]
        tracing::trace!(
            target: "plico::perf::frame",
            window_id = %self.window_key,
            node_count,
            build_ms = build_frame_ms,
            declaration_ms = source_sample.sample_declaration_ms,
            declaration_passes = source_sample.declaration_passes,
            sync_ms = source_sample.sample_sync_ms,
            backend_ms = source_sample.sample_backend_ms,
            layout_runs = source_sample.layout_runs,
            flatten_visits = source_sample.flatten_visits,
            scene_ms,
            scene_commands = source_sample.scene_commands,
            scene_reused = source_sample.scene_reused,
            text_native = text_stats.native,
            text_fallback = text_stats.fallbacks(),
            text_explicit = text_stats.explicit,
            text_unavailable = text_stats.unavailable,
            text_unsupported = text_stats.unsupported,
            text_multiline = text_stats.multiline,
            text_rejected = text_stats.rejected,
            text_native_hits = text_stats.native_hits,
            text_native_misses = text_stats.native_misses,
            text_parley_hits = text_stats.parley_hits,
            text_parley_misses = text_stats.parley_misses,
            text_hit_rate = text_stats.hit_rate(),
            present_ms,
            prepare_ms = budget.map(|sample| sample.prepare_ms),
            upload_ms = budget.map(|sample| sample.upload_ms),
            encode_ms = budget.map(|sample| sample.encode_ms),
            submit_ms = budget.map(|sample| sample.submit_ms),
            backdrop_copies = budget.map(|sample| sample.backdrop_copies),
            backdrop_mip_passes = budget.map(|sample| sample.backdrop_mip_passes),
            backdrop_filter_pixels = budget.map(|sample| sample.backdrop_filter_pixels),
            backdrop_effect_pixels = budget.map(|sample| sample.backdrop_effect_pixels),
            gpu_ms = budget.and_then(|sample| sample.gpu_ms),
            presented = presented && !present_skipped,
            present_skipped,
            frame_accepted = presented,
            "frame.complete"
        );
        self.frame_stats
            .update(build_frame_ms, scene_ms, present_ms, node_count);
        (self.frame_stats.viewport_w, self.frame_stats.viewport_h) = shell.logical_size();
        if let Some(budget) = budget {
            self.frame_stats.apply_budget(budget);
        }
        self.frame_stats.damage_coverage = if presented {
            shell.damage_coverage()
        } else {
            None
        };
        self.source.augment_frame_stats(&mut self.frame_stats);
        self.source.push_frame_stats(&self.frame_stats);
        if let Some(metrics) = &self.hud_metrics {
            metrics.borrow_mut().observe(
                Instant::now(),
                self.frame_stats,
                presented && !present_skipped,
            );
        }
        #[cfg(feature = "recording")]
        if presented {
            let (width, height) = shell.size();
            self.recording.sample(
                &shell.renderer,
                [width, height],
                present_skipped,
                frame_measurement.id(),
                [build_frame_ms, scene_ms, present_ms],
            );
        }
        if shell.surface_acquire_pending() || shell.presentation_deferred() {
            // The worker will wake us once. Do not turn a normal wait into an
            // immediate failed-present retry and redundant UI/scene work.
            self.present_retry_pending = false;
        } else if update_present_retry(presented, &mut self.present_retry_pending) {
            shell.window().request_redraw();
        }
    }
}
