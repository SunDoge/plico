-- One row per successful present. Chrome JSON timestamps are imported in ns.
CREATE PERFETTO VIEW plico_presented AS
WITH events AS (
  SELECT ts, arg_set_id, LAG(arg_set_id) OVER (PARTITION BY track_id ORDER BY ts, id) AS preceding
  FROM slice WHERE extract_arg(arg_set_id, 'args.message') IN ('frame.complete', 'wgpu surface timing')
)
SELECT ts,
       CAST(extract_arg(preceding, 'args.acquire_ms') AS DOUBLE) AS acquire_ms,
       CAST(extract_arg(preceding, 'args.surface_present_ms') AS DOUBLE) AS surface_present_ms,
       CAST(extract_arg(preceding, 'args.pre_present_notify_ms') AS DOUBLE) AS pre_present_notify_ms,
       CAST(extract_arg(preceding, 'args.queue_present_ms') AS DOUBLE) AS queue_present_ms,
       extract_arg(arg_set_id, 'args.window_id') AS window_id,
       CAST(extract_arg(arg_set_id, 'args.build_ms') AS DOUBLE) AS build_ms,
       CAST(extract_arg(arg_set_id, 'args.scene_ms') AS DOUBLE) AS scene_ms,
       CAST(extract_arg(arg_set_id, 'args.present_ms') AS DOUBLE) AS present_ms,
       CAST(extract_arg(arg_set_id, 'args.prepare_ms') AS DOUBLE) AS prepare_ms,
       CAST(extract_arg(arg_set_id, 'args.upload_ms') AS DOUBLE) AS upload_ms,
       CAST(extract_arg(arg_set_id, 'args.encode_ms') AS DOUBLE) AS encode_ms,
       CAST(extract_arg(arg_set_id, 'args.submit_ms') AS DOUBLE) AS submit_ms,
       CAST(extract_arg(arg_set_id, 'args.backdrop_copies') AS INTEGER) AS backdrop_copies,
       CAST(extract_arg(arg_set_id, 'args.backdrop_mip_passes') AS INTEGER) AS backdrop_mip_passes,
       CAST(extract_arg(arg_set_id, 'args.backdrop_filter_pixels') AS INTEGER) AS backdrop_filter_pixels,
       CAST(extract_arg(arg_set_id, 'args.backdrop_effect_pixels') AS INTEGER) AS backdrop_effect_pixels,
       CAST(extract_arg(arg_set_id, 'args.gpu_ms') AS DOUBLE) AS gpu_ms
FROM events
WHERE extract_arg(arg_set_id, 'args.message') = 'frame.complete'
  AND extract_arg(arg_set_id, 'args.presented') = 'true';

CREATE PERFETTO VIEW plico_warm_frames AS
SELECT *, build_ms + scene_ms + present_ms AS frame_ms FROM (
  SELECT *, (ts - MIN(ts) OVER (PARTITION BY window_id)) / 1e6 AS elapsed_ms,
         (ts - LAG(ts) OVER (PARTITION BY window_id ORDER BY ts)) / 1e6 AS interval_ms
  FROM plico_presented
) WHERE elapsed_ms >= 1000;

SELECT window_id, COUNT(*) AS frames,
       ROUND(PERCENTILE(interval_ms, 95), 2) AS interval_p95_ms,
       ROUND(PERCENTILE(frame_ms, 50), 2) AS frame_p50_ms,
       ROUND(PERCENTILE(frame_ms, 95), 2) AS frame_p95_ms,
       ROUND(PERCENTILE(present_ms, 95), 2) AS present_p95_ms,
       COUNT(gpu_ms) AS gpu_samples,
       ROUND(PERCENTILE(gpu_ms, 95), 2) AS gpu_p95_ms
FROM plico_warm_frames GROUP BY window_id ORDER BY window_id;

-- The ten longest frames per window, with timestamps for timeline inspection.
SELECT window_id, ts AS trace_ts_ns, ROUND(frame_ms, 2) AS frame_ms,
       ROUND(build_ms, 2) AS build_ms, ROUND(scene_ms, 2) AS scene_ms,
       ROUND(present_ms, 2) AS present_ms, ROUND(gpu_ms, 2) AS latest_gpu_ms,
       ROUND(acquire_ms, 2) AS acquire_ms, ROUND(surface_present_ms, 2) AS surface_present_ms,
       ROUND(pre_present_notify_ms, 2) AS pre_present_notify_ms,
       ROUND(queue_present_ms, 2) AS queue_present_ms,
       ROUND(encode_ms, 2) AS encode_ms, ROUND(submit_ms, 2) AS submit_ms,
       backdrop_copies, backdrop_mip_passes, backdrop_filter_pixels, backdrop_effect_pixels
FROM (
  SELECT *, ROW_NUMBER() OVER (PARTITION BY window_id ORDER BY frame_ms DESC, ts) AS rank
  FROM plico_warm_frames
) WHERE rank <= 10 ORDER BY window_id, rank;

-- Compare ordinary and delayed present intervals at each refresh rate.
-- Acquire and surface_present are optional nested parts of present_ms.
WITH periods(hz) AS (VALUES (60), (120))
SELECT window_id, hz, CASE WHEN interval_ms > 1500.0 / hz THEN 'late' ELSE 'regular' END AS cadence,
       COUNT(*) AS frames,
       ROUND(AVG(build_ms), 2) AS avg_build_ms, ROUND(AVG(scene_ms), 2) AS avg_scene_ms,
       ROUND(AVG(present_ms), 2) AS avg_present_ms, ROUND(AVG(acquire_ms), 2) AS avg_acquire_ms,
       ROUND(AVG(surface_present_ms), 2) AS avg_surface_present_ms,
       ROUND(AVG(pre_present_notify_ms), 2) AS avg_pre_present_notify_ms,
       ROUND(AVG(queue_present_ms), 2) AS avg_queue_present_ms,
       ROUND(AVG(backdrop_copies), 2) AS avg_copies,
       ROUND(AVG(backdrop_mip_passes), 2) AS avg_filter_passes,
       ROUND(AVG(backdrop_filter_pixels)) AS avg_filter_pixels,
       ROUND(AVG(backdrop_effect_pixels)) AS avg_effect_pixels
FROM plico_warm_frames CROSS JOIN periods GROUP BY window_id, hz, cadence;

-- Long intervals between application presents. Use the row corresponding to
-- the actual display. 1.5 periods tolerates jitter around the nominal period.
WITH periods(hz) AS (VALUES (60), (120)), intervals AS (
  SELECT window_id, hz, ts, interval_ms > 1500.0 / hz AS late
  FROM plico_warm_frames CROSS JOIN periods
), numbered AS (
  SELECT *, SUM(1 - late) OVER (PARTITION BY window_id, hz ORDER BY ts) AS run_id
  FROM intervals
), runs AS (
  SELECT window_id, hz, run_id, SUM(late) AS streak FROM numbered GROUP BY window_id, hz, run_id
)
SELECT window_id, hz, SUM(streak) AS late_intervals, MAX(streak) AS longest_streak
FROM runs GROUP BY window_id, hz ORDER BY window_id, hz;

-- Optional phase markers emitted by the single-window Showcase profiler.
WITH phases AS (
  SELECT ts, LEAD(ts) OVER (ORDER BY ts) AS next_ts,
         extract_arg(arg_set_id, 'args.phase') AS phase
  FROM slice WHERE extract_arg(arg_set_id, 'args.message') = 'showcase.phase'
)
SELECT w.window_id, p.phase, COUNT(*) AS frames,
       ROUND(PERCENTILE(w.interval_ms, 95), 2) AS interval_p95_ms,
       ROUND(AVG(w.backdrop_filter_pixels)) AS avg_filter_pixels,
       SUM(w.interval_ms > 25.0) AS intervals_above_25ms
FROM plico_warm_frames w JOIN phases p ON w.ts >= p.ts AND (w.ts < p.next_ts OR p.next_ts IS NULL)
WHERE (SELECT COUNT(DISTINCT window_id) FROM plico_presented) = 1
GROUP BY w.window_id, p.phase ORDER BY w.window_id, p.phase;
