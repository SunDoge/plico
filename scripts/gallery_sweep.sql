-- Virtual-clock CPU work only. Keep cold frames out of steady-state percentiles.
CREATE OR REPLACE TEMP TABLE gallery_samples AS
SELECT *, build_ms + paint_ms AS cpu_ms
FROM read_ndjson(getvariable('recording'));

CREATE OR REPLACE TEMP VIEW gallery_summary AS
SELECT page, phase, count(*) AS samples,
    countif(paint_runs > 0) AS painted_frames,
    median(nodes) AS nodes, median(layout_runs) AS layouts,
    round(median(build_ms), 4) AS build_p50,
    round(median(paint_ms), 4) AS paint_p50,
    round(median(cpu_ms), 4) AS cpu_p50,
    round(quantile_cont(cpu_ms, .95), 4) AS cpu_p95
FROM gallery_samples
GROUP BY page, phase;

FROM gallery_summary
WHERE phase <> 'cold'
QUALIFY row_number() OVER (PARTITION BY phase ORDER BY cpu_p95 DESC, page) <= 5
ORDER BY phase, cpu_p95 DESC, page;
