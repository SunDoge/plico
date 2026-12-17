-- One recording per session. Keep the schema stable even with no GPU samples.
CREATE OR REPLACE TEMP TABLE frame_events AS
FROM read_ndjson(getvariable('recording'), ignore_errors = true, columns = {
    kind: 'VARCHAR', version: 'INTEGER', dropped: 'UBIGINT',
    frame_id: 'UBIGINT', 'window': 'UBIGINT', start_us: 'UBIGINT',
    presented: 'BOOLEAN', resized: 'BOOLEAN', node_count: 'UBIGINT',
    redraw_ms: 'DOUBLE', build_ms: 'DOUBLE', scene_ms: 'DOUBLE',
    present_ms: 'DOUBLE', prepare_ms: 'DOUBLE', upload_ms: 'DOUBLE',
    encode_ms: 'DOUBLE', submit_ms: 'DOUBLE', gpu_ms: 'DOUBLE',
    upload_bytes: 'UBIGINT', draw_calls: 'UBIGINT', passes: 'UBIGINT',
    layer_bytes: 'UBIGINT', acquire_ms: 'DOUBLE', surface_configure_ms: 'DOUBLE',
    scene_prepare_ms: 'DOUBLE', queue_present_ms: 'DOUBLE',
    pipeline_create_ms: 'DOUBLE', present_mode: 'VARCHAR',
    displayed_ns: 'UBIGINT', refresh_ns: 'UBIGINT', discarded: 'BOOLEAN'
}) WITH ORDINALITY;

-- A killed writer can leave a partial final line. Reject gaps elsewhere and
-- duplicate IDs before a join could silently inflate the frame count.
CREATE OR REPLACE TEMP TABLE recording_status AS
SELECT CASE
    WHEN count(*) FILTER (kind = 'header') <> 1
      OR count(*) FILTER (ordinality = 1 AND kind = 'header' AND version = 1) <> 1
        THEN error('Missing or unsupported frame header')
    WHEN count(*) FILTER (kind IS NULL OR kind NOT IN ('header','cpu','gpu','display','end'))
         > IF(last(kind ORDER BY ordinality) IS NULL, 1, 0)
        THEN error('Invalid frame record')
    WHEN count(*) FILTER (kind = 'end') > 0
      AND (count(*) FILTER (kind = 'end') <> 1
           OR last(kind ORDER BY ordinality) IS DISTINCT FROM 'end' OR max(dropped) IS NULL)
        THEN error('Invalid frame footer')
    WHEN count(*) FILTER (kind = 'cpu') <> count(DISTINCT frame_id) FILTER (kind = 'cpu')
      OR count(*) FILTER (kind = 'gpu') <> count(DISTINCT frame_id) FILTER (kind = 'gpu')
      OR count(*) FILTER (kind = 'display') <> count(DISTINCT frame_id) FILTER (kind = 'display')
        THEN error('Duplicate or missing frame ID')
    ELSE count(*) FILTER (kind = 'end') = 1
END AS complete, max(dropped) AS dropped
FROM frame_events;

CREATE OR REPLACE TEMP TABLE frames AS
SELECT c.* EXCLUDE (kind, version, dropped, ordinality, gpu_ms, displayed_ns, refresh_ns, discarded),
    g.gpu_ms, d.displayed_ns, d.refresh_ns, d.discarded
FROM frame_events c LEFT JOIN frame_events g
    ON g.kind = 'gpu' AND c.frame_id = g.frame_id
LEFT JOIN frame_events d ON d.kind = 'display' AND c.frame_id = d.frame_id
WHERE c.kind = 'cpu';

-- Keep display intervals separate from CPU stages: they include idle gaps.
CREATE OR REPLACE TEMP VIEW frame_display AS
SELECT frame_id, "window", displayed_ns,
    (displayed_ns - lag(displayed_ns) OVER (
        PARTITION BY "window" ORDER BY displayed_ns
    )) / 1e6 AS interval_ms,
    nullif(refresh_ns, 0) / 1e6 AS refresh_ms
FROM frames WHERE displayed_ns IS NOT NULL;

SELECT *, (SELECT count(*) FROM frames) AS redraws,
    (SELECT count(*) FROM frames WHERE presented) AS presented,
    (SELECT count(*) FROM frame_display) AS displayed,
    (SELECT count(*) FROM frames WHERE discarded) AS discarded,
    (SELECT count(*) FROM frames WHERE presented AND gpu_ms IS NULL) AS missing_gpu,
    (SELECT count(*) FROM frame_events ANTI JOIN frames USING (frame_id)
     WHERE kind = 'gpu') AS orphan_gpu
FROM recording_status;

CREATE OR REPLACE TEMP VIEW frame_percentiles AS
WITH timings AS (
    UNPIVOT frames ON COLUMNS('.*_ms$') INTO NAME stage VALUE ms
)
SELECT stage, count(ms) AS samples,
    round(quantile_disc(ms, 0.50), 4) AS p50,
    round(quantile_disc(ms, 0.95), 4) AS p95,
    round(quantile_disc(ms, 0.99), 4) AS p99
FROM timings WHERE presented
GROUP BY stage;

FROM frame_percentiles ORDER BY p95 DESC;
