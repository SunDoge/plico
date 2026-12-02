-- One row per successful present. Chrome JSON timestamps are imported in ns.
CREATE PERFETTO VIEW plico_presented AS
SELECT ts, extract_arg(arg_set_id, 'args.window_id') AS window_id,
       CAST(extract_arg(arg_set_id, 'args.build_ms') AS DOUBLE) AS build_ms,
       CAST(extract_arg(arg_set_id, 'args.scene_ms') AS DOUBLE) AS scene_ms,
       CAST(extract_arg(arg_set_id, 'args.present_ms') AS DOUBLE) AS present_ms,
       CAST(extract_arg(arg_set_id, 'args.gpu_ms') AS DOUBLE) AS gpu_ms
FROM slice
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
       ROUND(present_ms, 2) AS present_ms, ROUND(gpu_ms, 2) AS gpu_ms
FROM (
  SELECT *, ROW_NUMBER() OVER (PARTITION BY window_id ORDER BY frame_ms DESC, ts) AS rank
  FROM plico_warm_frames
) WHERE rank <= 10 ORDER BY window_id, rank;
