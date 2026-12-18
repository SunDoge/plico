-- CPU-side redraw durations for actual resize submissions only.
SELECT regexp_extract(filename, '-(exact|reuse)\.frames$', 1) AS variant,
       count(*) AS resized_frames, count(surface_configure_ms) AS reconfigures,
       round(median(submit_ms), 3) AS submit_p50,
       round(median(redraw_ms), 3) AS redraw_p50,
       round(quantile_cont(redraw_ms, .95), 3) AS redraw_p95,
       round(max(redraw_ms), 3) AS redraw_max
FROM read_ndjson_auto('bench-*.frames', filename=true, union_by_name=true)
WHERE kind='cpu' AND presented AND resized
GROUP BY variant;

-- First presented frame after the last resize, triggered by Tab.
WITH shots AS (
    SELECT *, max(frame_id) FILTER (WHERE resized) OVER (PARTITION BY filename) AS last_resize
    FROM read_ndjson_auto('shot-*.frames', filename=true, union_by_name=true)
    WHERE kind='cpu' AND presented
)
SELECT filename, redraw_ms, submit_ms
FROM shots WHERE frame_id > last_resize
QUALIFY row_number() OVER (PARTITION BY filename ORDER BY frame_id)=1;
